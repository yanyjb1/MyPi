// Unified built-in rule registry, layered `audit.json` policy resolution, and command/glob matching.

use crate::server::agent::tools::contract::audit::{AuditPolicy, AuditRules};

// Effective action for a rule hit or custom command match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Allow,
    Warn,
    Block,
}

// Single source of truth for all built-in shell safety rules, their wire ids, and default tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    // Default critical (block) rules.
    RmSystemRoot,
    DeviceWrite,
    DiskWipe,
    ForkBomb,
    ReverseShell,
    ProcessTermination,
    CredentialWrite,
    SystemShutdown,
    HistoryWipe,
    // Default high (warn) rules.
    RmOutOfZone,
    RmRecursive,
    MvOutOfZone,
    BulkDeleteOutOfZone,
    PipeToShell,
    PrivilegeElevation,
    PermissionEscalation,
    Killall,
    GitDestructive,
    NetworkExfil,
    SystemService,
    ContainerPrivileged,
    GlobalInstall,
    CredentialAccess,
    // Opt-in (default allow) rules.
    Heredoc,
    RedirectWrite,
    InlineScript,
    InPlaceEdit,
    NetworkDownload,
    BackgroundJob,
    EnvDump,
}

impl Rule {
    const ALL: &[Rule] = &[
        Rule::RmSystemRoot,
        Rule::DeviceWrite,
        Rule::DiskWipe,
        Rule::ForkBomb,
        Rule::ReverseShell,
        Rule::ProcessTermination,
        Rule::CredentialWrite,
        Rule::SystemShutdown,
        Rule::HistoryWipe,
        Rule::RmOutOfZone,
        Rule::RmRecursive,
        Rule::MvOutOfZone,
        Rule::BulkDeleteOutOfZone,
        Rule::PipeToShell,
        Rule::PrivilegeElevation,
        Rule::PermissionEscalation,
        Rule::Killall,
        Rule::GitDestructive,
        Rule::NetworkExfil,
        Rule::SystemService,
        Rule::ContainerPrivileged,
        Rule::GlobalInstall,
        Rule::CredentialAccess,
        Rule::Heredoc,
        Rule::RedirectWrite,
        Rule::InlineScript,
        Rule::InPlaceEdit,
        Rule::NetworkDownload,
        Rule::BackgroundJob,
        Rule::EnvDump,
    ];

    pub(crate) const fn id(self) -> &'static str {
        match self {
            Rule::RmSystemRoot => "rm-system-root",
            Rule::DeviceWrite => "device-write",
            Rule::DiskWipe => "disk-wipe",
            Rule::ForkBomb => "fork-bomb",
            Rule::ReverseShell => "reverse-shell",
            Rule::ProcessTermination => "process-termination",
            Rule::CredentialWrite => "credential-write",
            Rule::SystemShutdown => "system-shutdown",
            Rule::HistoryWipe => "history-wipe",
            Rule::RmOutOfZone => "rm-out-of-zone",
            Rule::RmRecursive => "rm-recursive",
            Rule::MvOutOfZone => "mv-out-of-zone",
            Rule::BulkDeleteOutOfZone => "bulk-delete-out-of-zone",
            Rule::PipeToShell => "pipe-to-shell",
            Rule::PrivilegeElevation => "privilege-elevation",
            Rule::PermissionEscalation => "permission-escalation",
            Rule::Killall => "killall",
            Rule::GitDestructive => "git-destructive",
            Rule::NetworkExfil => "network-exfil",
            Rule::SystemService => "system-service",
            Rule::ContainerPrivileged => "container-privileged",
            Rule::GlobalInstall => "global-install",
            Rule::CredentialAccess => "credential-access",
            Rule::Heredoc => "heredoc",
            Rule::RedirectWrite => "redirect-write",
            Rule::InlineScript => "inline-script",
            Rule::InPlaceEdit => "in-place-edit",
            Rule::NetworkDownload => "network-download",
            Rule::BackgroundJob => "background-job",
            Rule::EnvDump => "env-dump",
        }
    }

    pub(crate) const fn default_action(self) -> Action {
        match self {
            Rule::RmSystemRoot
            | Rule::DeviceWrite
            | Rule::DiskWipe
            | Rule::ForkBomb
            | Rule::ReverseShell
            | Rule::ProcessTermination
            | Rule::CredentialWrite
            | Rule::SystemShutdown
            | Rule::HistoryWipe => Action::Block,
            Rule::RmOutOfZone
            | Rule::RmRecursive
            | Rule::MvOutOfZone
            | Rule::BulkDeleteOutOfZone
            | Rule::PipeToShell
            | Rule::PrivilegeElevation
            | Rule::PermissionEscalation
            | Rule::Killall
            | Rule::GitDestructive
            | Rule::NetworkExfil
            | Rule::SystemService
            | Rule::ContainerPrivileged
            | Rule::GlobalInstall
            | Rule::CredentialAccess => Action::Warn,
            Rule::Heredoc
            | Rule::RedirectWrite
            | Rule::InlineScript
            | Rule::InPlaceEdit
            | Rule::NetworkDownload
            | Rule::BackgroundJob
            | Rule::EnvDump => Action::Allow,
        }
    }
}

pub(crate) fn is_known_rule(entry: &str) -> bool {
    Rule::ALL.iter().any(|r| r.id().eq_ignore_ascii_case(entry))
}

// Whether an output redirection target is a harmless null sink rather than a real file write.
pub(crate) fn is_null_sink(target: &str) -> bool {
    matches!(
        target.to_ascii_lowercase().as_str(),
        "/dev/null" | "nul" | "$null" | "null"
    )
}

// Resolve a built-in rule hit with strict layer precedence: session_block > project > global > default, and within warn only same-or-higher allowlists can permit.
pub(crate) fn resolve_rule(
    policy: &AuditPolicy,
    rule: Rule,
    atom_text: &str,
    verb: &str,
    ci: bool,
) -> Action {
    let rule_id = rule.id();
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

    let action = rule.default_action();
    if action == Action::Warn
        && (list_matches(&policy.session_allow, Some(rule_id), atom_text, verb, ci)
            || list_matches(&policy.project.allow, Some(rule_id), atom_text, verb, ci)
            || list_matches(&policy.global.allow, Some(rule_id), atom_text, verb, ci))
    {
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

// A bare entry without whitespace or globs matches the extracted command verb; anything else uses glob matching on the formatted atom.
fn matches_command(entry: &str, atom_text: &str, verb: &str, ci: bool) -> bool {
    let bare = !entry.contains(char::is_whitespace) && !entry.contains(['*', '?']);
    if bare {
        !verb.is_empty() && entry.eq_ignore_ascii_case(verb)
    } else {
        glob_matches(entry, atom_text, ci)
    }
}

// Glob matcher supporting `*` (any sequence) and `?` (single char) for session-scoped approvals.
fn glob_matches(pattern: &str, candidate: &str, case_insensitive: bool) -> bool {
    let pat: Vec<char> = if case_insensitive {
        pattern.to_ascii_lowercase().chars().collect()
    } else {
        pattern.chars().collect()
    };
    let text: Vec<char> = if case_insensitive {
        candidate.to_ascii_lowercase().chars().collect()
    } else {
        candidate.chars().collect()
    };
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_p: Option<usize> = None;
    let mut star_t = 0usize;

    while ti < text.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == text[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == '*' {
            star_p = Some(pi);
            pi += 1;
            star_t = ti;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }
    pi == pat.len()
}
