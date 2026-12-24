// Experiment YAML loading, typed schema, and static validation.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_yaml::Value;

use super::matrix::{self, ExpandedBranch};
use super::roles;

// The two accepted experiment suffixes: the long `.orchestrator.yml` and the short `.orch.yml`.
const SPEC_SUFFIXES: [&str; 2] = [".orchestrator.yml", ".orch.yml"];

// Strip whichever accepted experiment suffix `name` ends with, yielding the base experiment name.
pub(crate) fn strip_spec_suffix(name: &str) -> Option<&str> {
    SPEC_SUFFIXES
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix))
}

// Whether `name` is an experiment file by suffix.
pub(crate) fn is_spec_file(name: &str) -> bool {
    strip_spec_suffix(name).is_some()
}

// Loaded experiment: metadata plus every expanded branch ready to run.
#[derive(Debug, Clone)]
pub(crate) struct Experiment {
    pub name: String,
    pub base_dir: PathBuf,
    pub concurrency: usize,
    pub branches: Vec<BranchSpec>,
}

#[derive(Debug, Clone)]
pub(crate) struct BranchSpec {
    pub branch_id: String,
    pub repeat_index: usize,
    pub seed: u64,
    pub params: BTreeMap<String, serde_json::Value>,
    pub spec: Spec,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spec {
    pub judge: String,
    #[serde(default = "default_max_rounds")]
    pub max_rounds: usize,
    #[serde(default = "default_concurrency")]
    pub concurrency: usize,
    #[serde(default = "default_retries")]
    pub retries: usize,
    pub roles: BTreeMap<String, RoleSpec>,
    #[serde(default)]
    pub probe: Vec<ProbeSpec>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoleSpec {
    #[serde(default)]
    pub human: bool,
    #[serde(skip)]
    pub group: String,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    // Display name for observers; a concrete role must set one, a template fills it from CSV or a `{{index}}` pattern.
    #[serde(default)]
    pub label: Option<String>,
    // CSV path (relative to base_dir) fanning this template into one role per `label`-bearing row.
    #[serde(default)]
    pub from: Option<String>,
    // Replication count for a self-contained template; `{{index}}` is filled per copy.
    #[serde(default)]
    pub count: Option<usize>,
    // Placeholders for the profile's `{{...}}` slots; a template fills these from CSV or `{{index}}`.
    #[serde(default)]
    pub vars: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ProbeWhen {
    Before,
    After,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProbeSpec {
    pub at: Vec<usize>,
    pub when: ProbeWhen,
    pub who: Vec<String>,
    #[serde(default = "default_probe_times")]
    pub times: usize,
    pub ask: Vec<String>,
}

fn default_max_rounds() -> usize {
    60
}

fn default_concurrency() -> usize {
    16
}

fn default_retries() -> usize {
    3
}

fn default_probe_times() -> usize {
    1
}

// Load, expand, and validate an experiment file from disk.
pub(crate) fn load(path: &Path) -> Result<Experiment> {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .context("invalid experiment file path")?;
    if !is_spec_file(file_name) {
        bail!(
            "experiment file must end with `.orchestrator.yml` or `.orch.yml`, got `{}`",
            path.display()
        );
    }
    let name = strip_spec_suffix(file_name).expect("checked by is_spec_file");
    if name.is_empty() {
        bail!("experiment file name before the suffix cannot be empty");
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read `{}`", path.display()))?;
    let base_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    parse_str(name, base_dir, &text)
}

// Parse and validate from YAML text.
pub(crate) fn parse_str(name: &str, base_dir: PathBuf, text: &str) -> Result<Experiment> {
    let raw: Value = serde_yaml::from_str(text).context("invalid orchestrator YAML")?;
    let map = raw
        .as_mapping()
        .context("orchestrator YAML root must be a mapping")?;
    if !map.contains_key(Value::String("roles".to_string()))
        || !map.contains_key(Value::String("judge".to_string()))
    {
        bail!("orchestrator YAML must contain both top-level `judge` and `roles`");
    }

    let expanded = matrix::expand(&raw)?;
    let mut branches = Vec::with_capacity(expanded.len());
    for ExpandedBranch {
        branch_id,
        repeat_index,
        seed,
        params,
        doc,
    } in expanded
    {
        let mut spec: Spec = serde_yaml::from_value(doc)
            .with_context(|| format!("invalid spec in branch `{branch_id}`"))?;
        let fanout = roles::expand(std::mem::take(&mut spec.roles), &base_dir)
            .with_context(|| format!("role expansion failed in branch `{branch_id}`"))?;
        spec.roles = fanout.roles;
        for probe in &mut spec.probe {
            let mut who = Vec::new();
            for role in std::mem::take(&mut probe.who) {
                match fanout.groups.get(&role) {
                    Some(keys) => who.extend(keys.iter().cloned()),
                    None => who.push(role),
                }
            }
            probe.who = who;
        }
        validate(&spec).with_context(|| format!("validation failed in branch `{branch_id}`"))?;
        branches.push(BranchSpec {
            branch_id,
            repeat_index,
            seed,
            params,
            spec,
        });
    }
    let has_human = branches
        .iter()
        .any(|b| b.spec.roles.values().any(|r| r.human));
    if has_human && branches.len() > 1 {
        bail!("experiments with `human: true` roles must expand to a single branch");
    }
    let concurrency = branches
        .first()
        .map(|b| b.spec.concurrency)
        .unwrap_or(default_concurrency());
    Ok(Experiment {
        name: name.to_string(),
        base_dir,
        concurrency,
        branches,
    })
}

fn validate(spec: &Spec) -> Result<()> {
    if spec.judge.trim().is_empty() {
        bail!("`judge` command cannot be empty");
    }
    if spec.max_rounds == 0 {
        bail!("`max_rounds` must be at least 1");
    }
    if spec.concurrency == 0 {
        bail!("`concurrency` must be at least 1");
    }
    if spec.roles.is_empty() {
        bail!("`roles` cannot be empty");
    }

    for (name, role) in &spec.roles {
        check_role_name(name)?;
        if role.label.as_deref().map_or(true, |l| l.trim().is_empty()) {
            bail!("role `{name}` must carry a non-empty `label`");
        }
        if role.human {
            if role.model.is_some() {
                bail!("role `{name}` sets `human: true` and must not set `model`");
            }
        } else {
            if role
                .profile
                .as_deref()
                .map_or(true, |p| p.trim().is_empty())
            {
                bail!("role `{name}` must set a non-empty `profile`");
            }
            if let Some(m) = &role.model
                && !m.contains(':')
            {
                bail!("role `{name}` model `{m}` must be formatted as `provider:model_id`");
            }
        }
    }

    for (idx, probe) in spec.probe.iter().enumerate() {
        if probe.at.is_empty() {
            bail!("`probe[{idx}].at` cannot be empty");
        }
        if probe.who.is_empty() {
            bail!("`probe[{idx}].who` cannot be empty");
        }
        for who in &probe.who {
            if !spec.roles.contains_key(who) {
                bail!("`probe[{idx}].who` references unknown role `{who}`");
            }
        }
        if probe.times == 0 {
            bail!("`probe[{idx}].times` must be at least 1");
        }
        if probe.ask.is_empty() {
            bail!("`probe[{idx}].ask` cannot be empty");
        }
    }

    Ok(())
}

fn check_role_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("role name cannot be empty");
    }
    if name == "all" {
        bail!("role name cannot be `all` (reserved for `say`)");
    }
    Ok(())
}
