// Experiment YAML loading, typed schema, and static validation.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use regex::Regex;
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
    #[serde(default = "default_repeat")]
    #[allow(dead_code)]
    pub repeat: usize,
    #[serde(default)]
    pub drop: f64,
    #[serde(default)]
    pub intro: Option<String>,
    pub roles: BTreeMap<String, RoleSpec>,
    #[serde(default)]
    pub circles: BTreeMap<String, CircleSpec>,
    #[serde(default)]
    pub knows: Vec<Vec<String>>,
    #[serde(default)]
    pub narrate: Vec<NarrateRule>,
    #[serde(default)]
    pub probe: Option<ProbeSpec>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoleSpec {
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CircleKind {
    Family,
    Org,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CircleSpec {
    pub kind: CircleKind,
    #[serde(default)]
    pub speak: Vec<String>,
    #[serde(default)]
    pub members: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NarrateRule {
    #[serde(default)]
    pub at: Option<usize>,
    #[serde(default)]
    pub every: Option<usize>,
    #[serde(default)]
    pub when: Option<WhenRule>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub say: Option<String>,
    #[serde(default)]
    pub join: Option<CircleAction>,
    #[serde(default)]
    pub leave: Option<CircleAction>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WhenRule {
    #[serde(default)]
    pub from: Option<String>,
    #[serde(rename = "match")]
    pub pattern: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CircleAction {
    pub who: String,
    pub circle: String,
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

fn default_repeat() -> usize {
    1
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

// Parse and validate from YAML text (shared by file loading and tests).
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
        let mut spec: Spec = serde_yaml::from_value(doc)
            .with_context(|| format!("invalid spec in branch `{branch_id}`"))?;
        validate(&mut spec).with_context(|| format!("validation failed in branch `{branch_id}`"))?;
        branches.push(BranchSpec {
            branch_id,
            repeat_index,
            seed,
            params,
            spec,
        });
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

fn validate(spec: &mut Spec) -> Result<()> {
    if spec.mode != "tick" {
        bail!("unsupported mode `{}`; only `tick` is supported", spec.mode);
    }
    if spec.max_ticks == 0 {
        bail!("`max_ticks` must be at least 1");
    }
    if spec.concurrency == 0 {
        bail!("`concurrency` must be at least 1");
    }
    if !(0.0..=1.0).contains(&spec.drop) || !spec.drop.is_finite() {
        bail!("`drop` must be a finite number in [0.0, 1.0], got {}", spec.drop);
    }
    if spec.roles.is_empty() {
        bail!("`roles` cannot be empty");
    }

    let mut namespace = BTreeSet::new();
    for (name, role) in &spec.roles {
        check_entity_name(name, "role")?;
        namespace.insert(name.clone());
        if let Some(m) = &role.model
            && !m.contains(':')
        {
            bail!("role `{name}` model `{m}` must be formatted as `provider:model_id`");
        }
    }

    for (cname, circle) in &mut spec.circles {
        check_entity_name(cname, "circle")?;
        if !namespace.insert(cname.clone()) {
            bail!("circle `{cname}` collides with an existing role name");
        }
        if circle.kind == CircleKind::Family && !circle.speak.is_empty() {
            bail!("family circle `{cname}` cannot define `speak`");
        }
        for who in &circle.speak {
            if !spec.roles.contains_key(who) {
                bail!("circle `{cname}` speak references unknown role `{who}`");
            }
        }
        for who in &circle.members {
            if !spec.roles.contains_key(who) {
                bail!("circle `{cname}` members references unknown role `{who}`");
            }
        }
        // In an org, everyone listed in `speak` is automatically a member.
        if circle.kind == CircleKind::Org {
            for who in &circle.speak {
                if !circle.members.contains(who) {
                    circle.members.push(who.clone());
                }
            }
        }
    }

    for (idx, pair) in spec.knows.iter().enumerate() {
        if pair.len() != 2 {
            bail!("`knows[{idx}]` must contain exactly 2 role names");
        }
        let (a, b) = (&pair[0], &pair[1]);
        if !spec.roles.contains_key(a) {
            bail!("`knows[{idx}]` references unknown role `{a}`");
        }
        if !spec.roles.contains_key(b) {
            bail!("`knows[{idx}]` references unknown role `{b}`");
        }
        if a == b {
            bail!("`knows[{idx}]` cannot pair role `{a}` with itself");
        }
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
    if rule.at.is_none() && rule.every.is_none() && rule.when.is_none() {
        bail!("`narrate[{idx}]` needs at least one trigger (`at`, `every`, or `when`)");
    }
    if let Some(step) = rule.every
        && step == 0
    {
        bail!("`narrate[{idx}].every` must be at least 1");
    }
    if let Some(when) = &rule.when {
        if let Some(from) = &when.from
            && !spec.roles.contains_key(from)
        {
            bail!("`narrate[{idx}].when.from` references unknown role `{from}`");
        }
        Regex::new(&when.pattern)
            .with_context(|| format!("`narrate[{idx}].when.match` is not a valid regex"))?;
    }
    if rule.say.is_none() && rule.join.is_none() && rule.leave.is_none() {
        bail!("`narrate[{idx}]` needs at least one action (`say`, `join`, or `leave`)");
    }
    if rule.say.is_some() {
        let Some(to) = &rule.to else {
            bail!("`narrate[{idx}]` has `say` without `to`");
        };
        if to != "all" && !spec.roles.contains_key(to) && !spec.circles.contains_key(to) {
            bail!("`narrate[{idx}].to` references unknown target `{to}`");
        }
    }
    if let Some(act) = &rule.join {
        validate_circle_action(idx, "join", act, spec)?;
    }
    if let Some(act) = &rule.leave {
        validate_circle_action(idx, "leave", act, spec)?;
    }
    Ok(())
}

fn validate_circle_action(idx: usize, op: &str, act: &CircleAction, spec: &Spec) -> Result<()> {
    if !spec.roles.contains_key(&act.who) {
        bail!("`narrate[{idx}].{op}.who` references unknown role `{}`", act.who);
    }
    let Some(circle) = spec.circles.get(&act.circle) else {
        bail!(
            "`narrate[{idx}].{op}.circle` references unknown circle `{}`",
            act.circle
        );
    };
    if circle.kind == CircleKind::Family {
        bail!(
            "`narrate[{idx}].{op}` cannot modify family circle `{}`",
            act.circle
        );
    }
    Ok(())
}

fn check_entity_name(name: &str, kind: &str) -> Result<()> {
    if name.is_empty() {
        bail!("{kind} name cannot be empty");
    }
    if name == "all" {
        bail!("{kind} name cannot be `all` (reserved for narrate)");
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '@' | '＠' | ':' | '：'))
    {
        bail!("{kind} name `{name}` cannot contain whitespace, `@`, or `:`");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_blueprint_example() {
        let yaml = r#"
mode: tick
max_ticks: 60
concurrency: 16
repeat: 2
drop: "{{drop}}"
matrix:
  model: ["deepseek:deepseek-chat", "deepseek:deepseek-chat-t06"]
  drop: [0, 0.1]
roles:
  赵太爷: { profile: villager, card: cards/zhao.md, title: 举人老爷 }
  阿Q:
    profile: villager
    model: "{{model}}"
    card: cards/aq.md
    title: 打短工的
  小芳: { profile: villager, card: cards/fang.md, title: 赵家女儿 }
  校长: { profile: scholar, card: cards/head.md, title: 校长 }
  经理: { profile: scholar, card: cards/boss.md, title: 经理 }
circles:
  赵家:   { kind: family, members: [赵太爷, 小芳] }
  县中学: { kind: org, speak: [校长], members: [小芳] }
  某公司: { kind: org, speak: [经理], members: [] }
knows:
  - [阿Q, 小芳]
narrate:
  - every: 1
    to: all
    say: （片刻过去）
  - when: { from: 赵太爷, match: "加税|捐" }
    to: 阿Q
    say: 你隐约听说要加捐了。
  - at: 26
    join: { who: 小芳, circle: 某公司 }
    leave: { who: 小芳, circle: 县中学 }
    to: 小芳
    say: 你毕业了，入职了某公司。
probe:
  at: [10, 30]
  who: [阿Q, 小芳]
  times: 3
  ask:
    - 让你记忆最深的是什么？
"#;
        let exp = parse_str("demo", PathBuf::from("."), yaml).unwrap();
        assert_eq!(exp.branches.len(), 8);
        // Org `speak` automatically becomes a member.
        let school = &exp.branches[0].spec.circles["县中学"];
        assert!(school.members.contains(&"校长".to_string()));
    }

    #[test]
    fn rejects_invalid_specs() {
        // Role and circle collision.
        let dup = "mode: tick\nroles:\n  A: {}\ncircles:\n  A: { kind: family, members: [A] }\n";
        assert!(parse_str("t", PathBuf::from("."), dup).is_err());

        // Family with speak.
        let fam = "mode: tick\nroles:\n  A: {}\ncircles:\n  F: { kind: family, speak: [A], members: [A] }\n";
        assert!(parse_str("t", PathBuf::from("."), fam).is_err());

        // Narrate join on family.
        let join_fam = "mode: tick\nroles:\n  A: {}\ncircles:\n  F: { kind: family, members: [A] }\nnarrate:\n  - at: 1\n    join: { who: A, circle: F }\n";
        assert!(parse_str("t", PathBuf::from("."), join_fam).is_err());
    }
}
