// Layered `audit.json` policy resolution and command/glob matching against the rule ids the tables declare.

use crate::server::agent::tools::contract::audit::{AuditPolicy, AuditRules};

// Effective action for a rule hit or custom command match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Action {
    Allow,
    Warn,
    Block,
}

// Resolve a rule hit with strict layer precedence: session_block > project > global > default, and within warn only same-or-higher allowlists can permit.
pub(crate) fn resolve_rule(
    policy: &AuditPolicy,
    rule_id: &str,
    default: Action,
    atom_text: &str,
    verb: &str,
    ci: bool,
) -> Action {
    if list_matches(&policy.session_block, Some(rule_id), atom_text, verb, ci) {
        return Action::Block;
    }

    if let Some(action) = layer_rule_action(&policy.project, rule_id) {
        return match action {
            Action::Warn
                if list_matches(&policy.session_allow, Some(rule_id), atom_text, verb, ci)
                    || list_matches(&policy.project.allow, None, atom_text, verb, ci) =>
            {
                Action::Allow
            }
            other => other,
        };
    }

    if let Some(action) = layer_rule_action(&policy.global, rule_id) {
        return match action {
            Action::Warn
                if list_matches(&policy.session_allow, Some(rule_id), atom_text, verb, ci)
                    || list_matches(&policy.project.allow, Some(rule_id), atom_text, verb, ci)
                    || list_matches(&policy.global.allow, None, atom_text, verb, ci) =>
            {
                Action::Allow
            }
            other => other,
        };
    }

    if default == Action::Warn
        && (list_matches(&policy.session_allow, Some(rule_id), atom_text, verb, ci)
            || list_matches(&policy.project.allow, Some(rule_id), atom_text, verb, ci)
            || list_matches(&policy.global.allow, Some(rule_id), atom_text, verb, ci))
    {
        return Action::Allow;
    }
    default
}

// Check custom (non-rule-id) command or glob entries in `audit.json` for one atom: session block > project > global, block > warn > allow.
pub(crate) fn resolve_custom(
    policy: &AuditPolicy,
    atom_text: &str,
    verb: &str,
    ci: bool,
) -> Option<(Action, String)> {
    if let Some(entry) = find_custom(&policy.session_block, atom_text, verb, ci) {
        return Some((Action::Block, entry.to_string()));
    }

    let hit = layer_custom_action(&policy.project, atom_text, verb, ci)
        .or_else(|| layer_custom_action(&policy.global, atom_text, verb, ci))?;

    if hit.0 == Action::Allow {
        return None;
    }
    if hit.0 == Action::Warn && list_matches(&policy.session_allow, None, atom_text, verb, ci) {
        return None;
    }
    Some(hit)
}

fn layer_rule_action(rules: &AuditRules, rule_id: &str) -> Option<Action> {
    if rules.block.iter().any(|e| e.eq_ignore_ascii_case(rule_id)) {
        return Some(Action::Block);
    }
    if rules.warn.iter().any(|e| e.eq_ignore_ascii_case(rule_id)) {
        return Some(Action::Warn);
    }
    if rules.allow.iter().any(|e| e.eq_ignore_ascii_case(rule_id)) {
        return Some(Action::Allow);
    }
    None
}

fn layer_custom_action(
    rules: &AuditRules,
    atom_text: &str,
    verb: &str,
    ci: bool,
) -> Option<(Action, String)> {
    if let Some(entry) = find_custom(&rules.block, atom_text, verb, ci) {
        return Some((Action::Block, entry.to_string()));
    }
    if let Some(entry) = find_custom(&rules.warn, atom_text, verb, ci) {
        return Some((Action::Warn, entry.to_string()));
    }
    if find_custom(&rules.allow, atom_text, verb, ci).is_some() {
        return Some((Action::Allow, String::new()));
    }
    None
}

// The first entry of one list that names a command shape rather than a rule id.
fn find_custom<'a>(
    list: &'a [String],
    atom_text: &str,
    verb: &str,
    ci: bool,
) -> Option<&'a str> {
    list.iter()
        .find(|e| !is_known_rule(e) && matches_command(e, atom_text, verb, ci))
        .map(String::as_str)
}

fn list_matches(
    list: &[String],
    rule_id: Option<&str>,
    atom_text: &str,
    verb: &str,
    ci: bool,
) -> bool {
    list.iter().any(|p| {
        rule_id.is_some_and(|id| p.eq_ignore_ascii_case(id))
            || (!is_known_rule(p) && matches_command(p, atom_text, verb, ci))
    })
}

// Whether an entry names a rule the tables declare rather than a command shape.
fn is_known_rule(entry: &str) -> bool {
    super::rules::is_rule_id(entry)
}

// A bare entry without whitespace or globs matches the extracted command verb; anything else globs the formatted atom.
fn matches_command(entry: &str, atom_text: &str, verb: &str, ci: bool) -> bool {
    let bare = !entry.contains(char::is_whitespace) && !entry.contains(['*', '?']);
    if bare {
        !verb.is_empty() && entry.eq_ignore_ascii_case(verb)
    } else {
        super::primitives::glob(entry, atom_text, ci)
    }
}
