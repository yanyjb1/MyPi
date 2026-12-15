// Shell safety classifier over parsed POSIX and PowerShell atomic commands: critical hits block, high hits warn or ask for approval.

use std::path::Path;

use super::atoms::{Atom, Dialect, parse};
use super::checks::{
    check_bulk_delete, check_credential_write, check_device_write, check_disk_wipe,
    check_fork_bomb, check_history_wipe, check_mv_out_of_zone, check_process_termination,
    check_reverse_shell, check_rm, check_system_shutdown, is_download_verb, is_mv_verb, is_rm_verb,
    is_shell_exec_verb, verb_key,
};
use super::checks_high::{
    check_container_privileged, check_credential_access, check_git_destructive,
    check_global_install, check_killall, check_network_exfil, check_permission_escalation,
    check_privilege_elevation, check_system_service, is_background_job, is_env_dump,
    is_in_place_edit, is_inline_script, is_network_download,
};
use super::pattern::{format_atom, suggest};
use super::policy::{Action, Rule, is_null_sink, resolve_custom, resolve_rule};
use crate::server::agent::tools::contract::audit::AuditPolicy;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::workspace::unverbatim;

// One classified hit. `atom_text` and `pattern` support per-atom session wildcard approvals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleHit {
    pub rule_id: String,
    pub tier: &'static str,
    pub atom_text: String,
    pub pattern: Option<String>,
}

// Classification verdict for one command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Warn(Vec<RuleHit>),
    Block(Vec<RuleHit>),
}

// Transparent command prefixes that wrap a real verb without being an interpreter/shell themselves.
const WRAPPERS: &[&str] = &[
    "sudo", "doas", "pkexec", "env", "nohup", "command", "exec", "builtin", "time", "nice",
    "ionice", "setsid", "stdbuf", "xargs", "busybox",
];

// Index of the real verb in `atom.words`, skipping leading wrappers, flags and env assignments.
fn verb_index(words: &[String]) -> Option<usize> {
    let mut i = 0usize;
    while i < words.len() {
        let key = verb_key(&words[i]);
        if WRAPPERS.contains(&key.as_str())
            || words[i].starts_with('-')
            || (words[i].contains('=') && !words[i].starts_with('-'))
        {
            i += 1;
            continue;
        }
        return Some(i);
    }
    None
}

// Deduplicate rule ids while preserving first-seen order.
pub(crate) fn dedup_ids(hits: &[RuleHit]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for h in hits {
        if !out.contains(&h.rule_id.as_str()) {
            out.push(h.rule_id.as_str());
        }
    }
    out.join("+")
}

// Shared entry point for `admit` and `alias`: canonicalizes zone, resolves policy, and classifies `command`.
pub(crate) fn inspect(env: &Env, command: &str) -> Verdict {
    let cwd = env.workspace.cwd();
    let zone = cwd
        .canonicalize()
        .map(unverbatim)
        .unwrap_or_else(|_| cwd.clone());
    let dialect = Dialect::of(&env.defaults.shell.backend);
    let policy = env
        .defaults
        .auditor
        .as_ref()
        .map(|a| a.policy(env.session, "shell", &cwd))
        .unwrap_or_default();
    classify(command, &zone, dialect, &policy)
}

fn critical(rule_id: impl Into<String>, atom_text: String) -> RuleHit {
    RuleHit {
        rule_id: rule_id.into(),
        tier: "critical",
        atom_text,
        pattern: None,
    }
}

fn high(rule_id: impl Into<String>, atom: &Atom, dialect: Dialect) -> RuleHit {
    let id = rule_id.into();
    let atom_text = format_atom(atom);
    let pattern = suggest(atom, &id, dialect);
    RuleHit {
        rule_id: id,
        tier: "high",
        atom_text,
        pattern,
    }
}

struct Collector<'a> {
    policy: &'a AuditPolicy,
    dialect: Dialect,
    blocked: Vec<RuleHit>,
    warned: Vec<RuleHit>,
}

impl<'a> Collector<'a> {
    fn new(policy: &'a AuditPolicy, dialect: Dialect) -> Self {
        Self {
            policy,
            dialect,
            blocked: Vec::new(),
            warned: Vec::new(),
        }
    }

    fn rule(&mut self, rule: Rule, atom: &Atom, verb: &str) {
        let atom_text = format_atom(atom);
        match resolve_rule(
            self.policy,
            rule,
            &atom_text,
            verb,
            self.dialect.case_insensitive(),
        ) {
            Action::Block => self.blocked.push(critical(rule.id(), atom_text)),
            Action::Warn => self.warned.push(high(rule.id(), atom, self.dialect)),
            Action::Allow => {}
        }
    }

    fn raw_rule(&mut self, rule: Rule, command: &str) {
        match resolve_rule(
            self.policy,
            rule,
            command,
            "",
            self.dialect.case_insensitive(),
        ) {
            Action::Block => self.blocked.push(critical(rule.id(), command.to_string())),
            Action::Warn => self.warned.push(RuleHit {
                rule_id: rule.id().to_string(),
                tier: "high",
                atom_text: command.to_string(),
                pattern: None,
            }),
            Action::Allow => {}
        }
    }

    fn custom(&mut self, atom: &Atom, verb: &str) {
        let atom_text = format_atom(atom);
        let ci = self.dialect.case_insensitive();
        if let Some((action, entry)) = resolve_custom(self.policy, &atom_text, verb, ci) {
            match action {
                Action::Block => self.blocked.push(critical(entry, atom_text)),
                Action::Warn => self.warned.push(high(entry, atom, self.dialect)),
                Action::Allow => {}
            }
        }
    }

    fn finish(mut self) -> Verdict {
        if !self.blocked.is_empty() {
            self.blocked.extend(self.warned);
            Verdict::Block(self.blocked)
        } else if !self.warned.is_empty() {
            Verdict::Warn(self.warned)
        } else {
            Verdict::Allow
        }
    }
}

// Classify one command line using dialect-aware atomic command parsing and layered `audit.json` policy. `zone` MUST be canonicalized by the caller.
pub(crate) fn classify(
    command: &str,
    zone: &Path,
    dialect: Dialect,
    policy: &AuditPolicy,
) -> Verdict {
    let atoms = parse(command, dialect);
    let raw_lower = command.to_ascii_lowercase();
    let mut hits = Collector::new(policy, dialect);

    if check_fork_bomb(&raw_lower) {
        hits.raw_rule(Rule::ForkBomb, command);
    }
    if check_reverse_shell(&raw_lower) {
        hits.raw_rule(Rule::ReverseShell, command);
    }

    let mut saw_download_pipe = false;

    for atom in &atoms {
        let vpos = verb_index(&atom.words);
        let verb = vpos.map(|i| verb_key(&atom.words[i])).unwrap_or_default();

        if atom.has_heredoc {
            hits.rule(Rule::Heredoc, atom, &verb);
        }
        if atom.redirects.iter().any(|r| !is_null_sink(r)) {
            hits.rule(Rule::RedirectWrite, atom, &verb);
        }

        let Some(vpos) = vpos else {
            // Bare redirections (`> /etc/passwd`, `> /dev/sda`) or standalone wrappers (`env`, `nohup`) have no inner verb.
            if check_credential_write(atom, "", 0) {
                hits.rule(Rule::CredentialWrite, atom, "");
            }
            if check_device_write(atom, "") {
                hits.rule(Rule::DeviceWrite, atom, "");
            }
            if check_history_wipe(atom, "", 0) {
                hits.rule(Rule::HistoryWipe, atom, "");
            }
            if atom.words.last().is_some_and(|w| verb_key(w) == "env") {
                hits.rule(Rule::EnvDump, atom, "env");
            }
            saw_download_pipe = false;
            continue;
        };

        // Opt-in feature checks & custom `audit.json` entries.
        if is_inline_script(atom, &verb, vpos) {
            hits.rule(Rule::InlineScript, atom, &verb);
        }
        if is_in_place_edit(atom, &verb, vpos) {
            hits.rule(Rule::InPlaceEdit, atom, &verb);
        }
        if is_network_download(atom, &verb, vpos) {
            hits.rule(Rule::NetworkDownload, atom, &verb);
        }
        if is_background_job(atom, &verb) {
            hits.rule(Rule::BackgroundJob, atom, &verb);
        }
        if is_env_dump(atom, &verb, vpos) {
            hits.rule(Rule::EnvDump, atom, &verb);
        }
        hits.custom(atom, &verb);

        // Critical tier checks.
        if is_rm_verb(&verb, dialect) {
            let (sys, out_zone, rec) = check_rm(atom, vpos, zone, dialect);
            if sys {
                hits.rule(Rule::RmSystemRoot, atom, &verb);
            }
            if out_zone {
                hits.rule(Rule::RmOutOfZone, atom, &verb);
            }
            if rec {
                hits.rule(Rule::RmRecursive, atom, &verb);
            }
        }
        if is_mv_verb(&verb, dialect) && check_mv_out_of_zone(atom, vpos, zone, dialect) {
            hits.rule(Rule::MvOutOfZone, atom, &verb);
        }
        if matches!(verb.as_str(), "find" | "fd" | "fdfind") && check_bulk_delete(atom, vpos, zone)
        {
            hits.rule(Rule::BulkDeleteOutOfZone, atom, &verb);
        }
        if check_device_write(atom, &verb) {
            hits.rule(Rule::DeviceWrite, atom, &verb);
        }
        if check_disk_wipe(atom, &verb) {
            hits.rule(Rule::DiskWipe, atom, &verb);
        }
        if check_process_termination(atom, &verb, vpos) {
            hits.rule(Rule::ProcessTermination, atom, &verb);
        }
        if check_credential_write(atom, &verb, vpos) {
            hits.rule(Rule::CredentialWrite, atom, &verb);
        }
        if check_system_shutdown(atom, &verb, vpos) {
            hits.rule(Rule::SystemShutdown, atom, &verb);
        }
        if check_history_wipe(atom, &verb, vpos) {
            hits.rule(Rule::HistoryWipe, atom, &verb);
        }

        // High tier checks.
        if saw_download_pipe && atom.piped_in && is_shell_exec_verb(&verb) {
            hits.rule(Rule::PipeToShell, atom, &verb);
        }
        if matches!(
            atom.words.first().map(|w| verb_key(w)).as_deref(),
            Some("eval" | "source" | "sh" | "bash" | "zsh" | "invoke-expression" | "iex")
        ) && atom.words.iter().any(|w| {
            let l = w.to_ascii_lowercase();
            l.contains("$(curl")
                || l.contains("$(wget")
                || l.contains("<(curl")
                || l.contains("<(wget")
                || l.contains("$(iwr")
                || l.contains("$(irm")
                || l.contains("$(invoke-webrequest")
        }) {
            hits.rule(Rule::PipeToShell, atom, &verb);
        }
        if check_privilege_elevation(atom, &verb, vpos) {
            hits.rule(Rule::PrivilegeElevation, atom, &verb);
        }
        if check_permission_escalation(atom, &verb, vpos) {
            hits.rule(Rule::PermissionEscalation, atom, &verb);
        }
        if check_killall(atom, &verb, vpos) {
            hits.rule(Rule::Killall, atom, &verb);
        }
        if check_git_destructive(atom, &verb, vpos) {
            hits.rule(Rule::GitDestructive, atom, &verb);
        }
        if check_network_exfil(atom, &verb, vpos) {
            hits.rule(Rule::NetworkExfil, atom, &verb);
        }
        if check_system_service(atom, &verb, vpos) {
            hits.rule(Rule::SystemService, atom, &verb);
        }
        if check_container_privileged(atom, &verb, vpos) {
            hits.rule(Rule::ContainerPrivileged, atom, &verb);
        }
        if check_global_install(atom, &verb, vpos) {
            hits.rule(Rule::GlobalInstall, atom, &verb);
        }
        if check_credential_access(atom, vpos) {
            hits.rule(Rule::CredentialAccess, atom, &verb);
        }

        saw_download_pipe = atom.piped_out && is_download_verb(&verb);
    }

    hits.finish()
}
