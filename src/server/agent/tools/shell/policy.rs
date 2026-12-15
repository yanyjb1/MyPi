// Layered `audit.json` policy resolution and opt-in shell feature detection.

use crate::server::agent::tools::contract::env::{AuditPolicy, AuditRules, glob_matches};

use super::atoms::Atom;

// Effective action for a rule hit or custom command match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Allow,
    Warn,
    Block,
}

// Built-in rule ids recognized in `audit.json` (`allow`, `warn`, or `block`).
const KNOWN_RULES: &[&str] = &[
    // Default critical (block) rules.
    "rm-system-root",
    "device-write",
    "disk-wipe",
    "fork-bomb",
    "reverse-shell",
    "process-termination",
    "credential-write",
    "system-shutdown",
    // Default high (warn) rules.
    "rm-out-of-zone",
    "rm-recursive",
    "mv-out-of-zone",
    "bulk-delete-out-of-zone",
    "pipe-to-shell",
    "privilege-elevation",
    "permission-escalation",
    "killall",
    "git-destructive",
    // Opt-in (default allow) rules.
    "heredoc",
    "redirect-write",
    "inline-script",
];

pub(crate) fn is_known_rule(entry: &str) -> bool {
    KNOWN_RULES.iter().any(|r| r.eq_ignore_ascii_case(entry))
}

// Whether an output redirection target is a harmless null sink rather than a real file write.
pub(crate) fn is_null_sink(target: &str) -> bool {
    matches!(
        target.to_ascii_lowercase().as_str(),
        "/dev/null" | "nul" | "$null" | "null"
    )
}

// Whether an atomic command runs inline code via an interpreter flag (`python -c`, `node -e`, `perl -e`, `pwsh -c`, etc.).
pub(crate) fn is_inline_script(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let args = &atom.words[vpos + 1..];
    match verb {
        "python" | "python3" | "python2" | "py" => args.iter().any(|a| a == "-c"),
        "node" | "nodejs" => args
            .iter()
            .any(|a| matches!(a.as_str(), "-e" | "--eval" | "-p" | "--print")),
        "deno" | "bun" => args.iter().any(|a| matches!(a.as_str(), "eval" | "-e")),
        "perl" | "ruby" => args.iter().any(|a| matches!(a.as_str(), "-e" | "-E")),
        "php" => args.iter().any(|a| a == "-r"),
        "lua" | "luajit" => args.iter().any(|a| a == "-e"),
        "pwsh" | "powershell" => args.iter().any(|a| {
            matches!(
                a.to_ascii_lowercase().as_str(),
                "-c" | "-cmd" | "-command" | "-e" | "-ec" | "-enc" | "-encodedcommand" | "-encoded"
            )
        }),
        "sh" | "bash" | "zsh" | "dash" => args.iter().any(|a| {
            a == "-c" || (a.starts_with('-') && !a.starts_with("--") && a[1..].contains('c'))
        }),
        _ => false,
    }
}

// Resolve a built-in rule hit against session block, project > global `audit.json` overrides, plus session/file command allowlists for warn hits.
pub(crate) fn resolve_rule(
    policy: &AuditPolicy,
    rule_id: &str,
    default_action: Action,
    atom_text: &str,
    ci: bool,
) -> Action {
    if policy.session_block.iter().any(|p| {
        p.eq_ignore_ascii_case(rule_id) || (!is_known_rule(p) && glob_matches(p, atom_text, ci))
    }) {
        return Action::Block;
    }

    let action = layer_rule_action(&policy.project, rule_id)
        .or_else(|| layer_rule_action(&policy.global, rule_id))
        .unwrap_or(default_action);

    if action == Action::Warn && allowed_by_command(policy, rule_id, atom_text, ci) {
        return Action::Allow;
    }
    action
}

// Check custom (non-rule-id) command or glob entries in `audit.json` for one atom: session block > project > global, block > warn > allow.
pub(crate) fn resolve_custom(
    policy: &AuditPolicy,
    atom_text: &str,
    verb: &str,
    ci: bool,
) -> Option<(Action, String)> {
    if let Some(entry) = policy
        .session_block
        .iter()
        .find(|p| !is_known_rule(p) && matches_command(p, atom_text, verb, ci))
    {
        return Some((Action::Block, entry.clone()));
    }

    let hit = layer_custom_action(&policy.project, atom_text, verb, ci)
        .or_else(|| layer_custom_action(&policy.global, atom_text, verb, ci))?;

    if hit.0 == Action::Allow {
        return None;
    }
    if hit.0 == Action::Warn
        && policy
            .session_allow
            .iter()
            .any(|p| !is_known_rule(p) && matches_command(p, atom_text, verb, ci))
    {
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
    if let Some(entry) = rules
        .block
        .iter()
        .find(|e| !is_known_rule(e) && matches_command(e, atom_text, verb, ci))
    {
        return Some((Action::Block, entry.clone()));
    }
    if let Some(entry) = rules
        .warn
        .iter()
        .find(|e| !is_known_rule(e) && matches_command(e, atom_text, verb, ci))
    {
        return Some((Action::Warn, entry.clone()));
    }
    if rules
        .allow
        .iter()
        .any(|e| !is_known_rule(e) && matches_command(e, atom_text, verb, ci))
    {
        return Some((Action::Allow, String::new()));
    }
    None
}

fn allowed_by_command(policy: &AuditPolicy, rule_id: &str, atom_text: &str, ci: bool) -> bool {
    let check = |list: &[String]| {
        list.iter().any(|p| {
            p.eq_ignore_ascii_case(rule_id)
                || (!is_known_rule(p) && glob_matches(p, atom_text, ci))
        })
    };
    check(&policy.session_allow) || check(&policy.project.allow) || check(&policy.global.allow)
}

// A bare entry without whitespace or globs matches the extracted command verb; anything else uses glob matching on the formatted atom.
fn matches_command(entry: &str, atom_text: &str, verb: &str, ci: bool) -> bool {
    let bare = !entry.contains(char::is_whitespace) && !entry.contains(['*', '?']);
    if bare {
        !verb.is_empty() && entry.eq_ignore_ascii_case(verb)
    } else {
        glob_matches(entry, atom_text, ci)
    }
}
