// Experiment YAML loading, typed schema, and static validation.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_yaml::Value;

use super::matrix::{self, ExpandedBranch};

pub(crate) const FILE_SUFFIX: &str = ".orchestrator.yml";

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
    pub mode: String,
    #[serde(default = "default_max_ticks")]
    pub max_ticks: usize,
    #[serde(default = "default_concurrency")]
    pub concurrency: usize,
    #[serde(default = "default_retries")]
    pub retries: usize,
    #[serde(default)]
    pub judge: Option<String>,
    pub roles: BTreeMap<String, RoleSpec>,
    #[serde(default)]
    pub narrate: Vec<NarrateRule>,
    #[serde(default)]
    pub probe: Option<ProbeSpec>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoleSpec {
    #[serde(default)]
    pub human: bool,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NarrateRule {
    #[serde(default)]
    pub at: Option<usize>,
    #[serde(default)]
    pub every: Option<usize>,
    pub to: String,
    pub say: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProbeSpec {
    pub at: Vec<usize>,
    pub who: Vec<String>,
    #[serde(default = "default_probe_times")]
    pub times: usize,
    pub ask: Vec<String>,
}

fn default_max_ticks() -> usize {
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
    let Some(name) = file_name.strip_suffix(FILE_SUFFIX) else {
        bail!(
            "experiment file must end with `{FILE_SUFFIX}`, got `{}`",
            path.display()
        );
    };
    if name.is_empty() {
        bail!("experiment file name before `{FILE_SUFFIX}` cannot be empty");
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
        || !map.contains_key(Value::String("mode".to_string()))
    {
        bail!("orchestrator YAML must contain both top-level `roles` and `mode`");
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
        let spec: Spec = serde_yaml::from_value(doc)
            .with_context(|| format!("invalid spec in branch `{branch_id}`"))?;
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
    if spec.mode != "tick" {
        bail!("unsupported mode `{}`; only `tick` is supported", spec.mode);
    }
    if spec.max_ticks == 0 {
        bail!("`max_ticks` must be at least 1");
    }
    if spec.concurrency == 0 {
        bail!("`concurrency` must be at least 1");
    }
    if spec.roles.is_empty() {
        bail!("`roles` cannot be empty");
    }

    for (name, role) in &spec.roles {
        check_role_name(name)?;
        if let Some(m) = &role.model
            && !m.contains(':')
        {
            bail!("role `{name}` model `{m}` must be formatted as `provider:model_id`");
        }
    }

    if let Some(cmd) = &spec.judge
        && cmd.trim().is_empty()
    {
        bail!("`judge` command cannot be empty");
    }

    for (idx, rule) in spec.narrate.iter().enumerate() {
        validate_narrate(idx, rule, spec)?;
    }

    if let Some(probe) = &spec.probe {
        if probe.at.is_empty() {
            bail!("`probe.at` cannot be empty");
        }
        if probe.who.is_empty() {
            bail!("`probe.who` cannot be empty");
        }
        for who in &probe.who {
            if !spec.roles.contains_key(who) {
                bail!("`probe.who` references unknown role `{who}`");
            }
        }
        if probe.times == 0 {
            bail!("`probe.times` must be at least 1");
        }
        if probe.ask.is_empty() {
            bail!("`probe.ask` cannot be empty");
        }
    }

    Ok(())
}

fn validate_narrate(idx: usize, rule: &NarrateRule, spec: &Spec) -> Result<()> {
    if rule.at.is_none() && rule.every.is_none() {
        bail!("`narrate[{idx}]` needs a schedule (`at` or `every`)");
    }
    if let Some(step) = rule.every
        && step == 0
    {
        bail!("`narrate[{idx}].every` must be at least 1");
    }
    if rule.to != "all" && !spec.roles.contains_key(&rule.to) {
        bail!("`narrate[{idx}].to` references unknown role `{}`", rule.to);
    }
    Ok(())
}

fn check_role_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("role name cannot be empty");
    }
    if name == "all" {
        bail!("role name cannot be `all` (reserved for narrate)");
    }
    Ok(())
}
