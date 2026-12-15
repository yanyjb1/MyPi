// Shell safety classifier over parsed POSIX and PowerShell atomic commands: critical hits block, high hits warn or ask for approval.

use std::path::Path;

use super::atoms::{Atom, Dialect, parse};
use super::pattern::{format_atom, suggest};
use super::policy::{Action, is_inline_script, is_null_sink, resolve_custom, resolve_rule};
use crate::server::agent::tools::contract::env::AuditPolicy;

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

// Whether a target path escapes both licensed zones (the session workspace and the system temp dir).
fn escapes_zone(target: &str, zone: &Path) -> bool {
    let t = target.to_ascii_lowercase();
    if t == "~"
        || t == "$home"
        || t == "${home}"
        || t == "$env:userprofile"
        || t == "%userprofile%"
        || t.starts_with("~/")
        || t.starts_with("~\\")
        || t.starts_with("$home/")
        || t.starts_with("${home}/")
    {
        return true;
    }
    let is_abs = target.starts_with('/')
        || target.starts_with('\\')
        || (target.len() >= 3
            && target.as_bytes()[0].is_ascii_alphabetic()
            && target.as_bytes()[1] == b':'
            && matches!(target.as_bytes()[2], b'\\' | b'/'));
    let abs = if is_abs {
        std::path::PathBuf::from(target)
    } else {
        zone.join(target)
    };
    let resolved = abs.canonicalize().unwrap_or_else(|_| lexical_abs(&abs));
    let tmp = std::env::temp_dir();
    let tmp_canon = tmp.canonicalize().unwrap_or_else(|_| tmp.clone());
    let in_tmp = resolved.starts_with(&tmp) || resolved.starts_with(&tmp_canon);
    let is_tmp_root = resolved == tmp || resolved == tmp_canon;
    !(resolved.starts_with(zone) || (in_tmp && !is_tmp_root))
}

fn lexical_abs(p: &Path) -> std::path::PathBuf {
    let mut out = std::path::PathBuf::from("/");
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

// Words that may stand in front of the real verb without being it.
const WRAPPERS: &[&str] = &[
    "sudo", "doas", "pkexec", "env", "nohup", "command", "exec", "builtin", "time", "nice",
    "ionice", "setsid", "stdbuf", "xargs", "busybox", "eval", "sh", "bash", "zsh", "dash",
];

// Strip directory prefix and `.exe` suffix from a command name and lowercase it.
fn verb_key(word: &str) -> String {
    let base = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let lower = base.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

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

    fn rule(&mut self, rule_id: &str, default_action: Action, atom: &Atom) {
        let atom_text = format_atom(atom);
        match resolve_rule(
            self.policy,
            rule_id,
            default_action,
            &atom_text,
            self.dialect.case_insensitive(),
        ) {
            Action::Block => self.blocked.push(critical(rule_id, atom_text)),
            Action::Warn => self.warned.push(high(rule_id, atom, self.dialect)),
            Action::Allow => {}
        }
    }

    fn raw_rule(&mut self, rule_id: &str, default_action: Action, command: &str) {
        match resolve_rule(
            self.policy,
            rule_id,
            default_action,
            command,
            self.dialect.case_insensitive(),
        ) {
            Action::Block => self.blocked.push(critical(rule_id, command.to_string())),
            Action::Warn => self.warned.push(RuleHit {
                rule_id: rule_id.to_string(),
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

const SYSTEM_ROOTS: &[&str] = &[
    "/",
    "/*",
    "/.",
    "/etc",
    "/usr",
    "/var",
    "/boot",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/opt",
    "/proc",
    "/sys",
    "/dev",
    "/run",
    "/srv",
    "c:\\",
    "c:/",
    "c:\\windows",
    "c:/windows",
    "c:\\program files",
    "c:/program files",
    "c:\\program files (x86)",
    "c:/program files (x86)",
    "c:\\system32",
    "c:/system32",
];

fn is_system_root(target: &str) -> bool {
    let tl = target.to_ascii_lowercase();
    let trimmed = tl.trim_end_matches(['/', '\\']);
    SYSTEM_ROOTS.contains(&tl.as_str()) || SYSTEM_ROOTS.contains(&trimmed)
}

fn is_rm_verb(verb: &str, dialect: Dialect) -> bool {
    match dialect {
        Dialect::Posix => verb == "rm",
        Dialect::Pwsh => matches!(
            verb,
            "remove-item" | "ri" | "rm" | "del" | "erase" | "rd" | "rmdir"
        ),
    }
}

fn is_mv_verb(verb: &str, dialect: Dialect) -> bool {
    match dialect {
        Dialect::Posix => verb == "mv",
        Dialect::Pwsh => matches!(verb, "move-item" | "mi" | "mv" | "move"),
    }
}

// Classify rm / Remove-Item on one atom: (system_root, out_of_zone, recursive_in_zone).
fn check_rm(atom: &Atom, vpos: usize, zone: &Path, dialect: Dialect) -> (bool, bool, bool) {
    let mut after_sep = false;
    let mut has_recursive = false;
    let mut targets: Vec<&str> = Vec::new();
    let mut i = vpos + 1;
    while i < atom.words.len() {
        let raw = atom.words[i].as_str();
        let lower = raw.to_ascii_lowercase();
        if !after_sep && raw == "--" {
            after_sep = true;
            i += 1;
            continue;
        }
        if !after_sep && raw.starts_with('-') {
            match dialect {
                Dialect::Posix => {
                    if lower == "--recursive"
                        || (!raw.starts_with("--") && (raw.contains('r') || raw.contains('R')))
                    {
                        has_recursive = true;
                    }
                }
                Dialect::Pwsh => {
                    if lower == "-recurse" || lower == "-r" || lower.starts_with("-rec") {
                        has_recursive = true;
                    } else if matches!(lower.as_str(), "-path" | "-literalpath")
                        && let Some(next) = atom.words.get(i + 1)
                    {
                        targets.push(next.as_str());
                        i += 2;
                        continue;
                    }
                }
            }
            i += 1;
            continue;
        }
        targets.push(raw);
        i += 1;
    }
    if targets.is_empty() {
        return (false, false, false);
    }
    let mut system_root = false;
    let mut out_of_zone = false;
    for t in &targets {
        if is_system_root(t) {
            system_root = true;
        } else if escapes_zone(t, zone) {
            out_of_zone = true;
        }
    }
    let recursive = !system_root && !out_of_zone && has_recursive;
    (system_root, out_of_zone, recursive)
}

fn check_mv_out_of_zone(atom: &Atom, vpos: usize, zone: &Path, dialect: Dialect) -> bool {
    let mut after_sep = false;
    let mut paths: Vec<&str> = Vec::new();
    let mut i = vpos + 1;
    while i < atom.words.len() {
        let raw = atom.words[i].as_str();
        let lower = raw.to_ascii_lowercase();
        if !after_sep && raw == "--" {
            after_sep = true;
            i += 1;
            continue;
        }
        if !after_sep && raw.starts_with('-') {
            if matches!(dialect, Dialect::Pwsh)
                && matches!(lower.as_str(), "-path" | "-literalpath" | "-destination")
                && let Some(next) = atom.words.get(i + 1)
            {
                paths.push(next.as_str());
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        paths.push(raw);
        i += 1;
    }
    paths.len() >= 2 && paths.iter().any(|p| escapes_zone(p, zone))
}

fn check_bulk_delete(atom: &Atom, vpos: usize, zone: &Path) -> bool {
    let rest = &atom.words[vpos + 1..];
    let split = rest
        .iter()
        .position(|t| t.starts_with('-'))
        .unwrap_or(rest.len());
    let roots = &rest[..split];
    let root_escapes = roots.iter().any(|r| escapes_zone(r, zone));
    let lower: Vec<String> = rest.iter().map(|s| s.to_ascii_lowercase()).collect();
    let delete_action = lower
        .iter()
        .any(|t| matches!(t.as_str(), "-delete" | "-execrm" | "-execdirrm" | "-xrm"));
    let exec_rm = lower.windows(2).any(|w| {
        matches!(w[0].as_str(), "-exec" | "-execdir" | "-x")
            && (w[1] == "rm" || w[1].starts_with("rm,"))
    });
    root_escapes && (delete_action || exec_rm)
}

fn check_device_write(atom: &Atom, verb: &str) -> bool {
    let redir_dev = atom.redirects.iter().any(|r| {
        let l = r.to_ascii_lowercase();
        l.starts_with("/dev/sd")
            || l.starts_with("/dev/nvme")
            || l.starts_with("/dev/hd")
            || l.starts_with("/dev/vd")
            || l.starts_with("/dev/disk")
            || l.starts_with("\\\\.\\physicaldrive")
    });
    if redir_dev {
        return true;
    }
    if verb == "dd"
        && atom
            .words
            .iter()
            .any(|w| w.to_ascii_lowercase().starts_with("of=/dev/"))
    {
        return true;
    }
    verb.starts_with("mkfs")
        || matches!(
            verb,
            "fdisk"
                | "parted"
                | "format-volume"
                | "clear-disk"
                | "initialize-disk"
                | "remove-partition"
        )
}

fn check_disk_wipe(atom: &Atom, verb: &str) -> bool {
    if matches!(verb, "shred" | "wipefs" | "sdelete") {
        return true;
    }
    verb == "dd"
        && atom.words.iter().any(|w| {
            let l = w.to_ascii_lowercase();
            l == "if=/dev/zero" || l == "if=/dev/urandom"
        })
}

fn check_fork_bomb(raw_lower: &str) -> bool {
    let classic = raw_lower.contains(":(){ :|:&") || raw_lower.contains(":(){:|:&");
    let lang = (raw_lower.contains("perl")
        || raw_lower.contains("python")
        || raw_lower.contains("ruby"))
        && raw_lower.contains("fork")
        && raw_lower.contains("while")
        && raw_lower.contains('&');
    classic || lang
}

fn check_reverse_shell(raw_lower: &str) -> bool {
    let bash_rev = raw_lower.contains("/dev/tcp/") && raw_lower.contains("bash");
    let nc_rev = (raw_lower.contains("nc ")
        || raw_lower.contains("ncat ")
        || raw_lower.contains("netcat "))
        && raw_lower.contains("-e ");
    let py_rev = raw_lower.contains("socket")
        && (raw_lower.contains("connect(") || raw_lower.contains("create_connection"))
        && (raw_lower.contains("system(")
            || raw_lower.contains("pty.spawn")
            || raw_lower.contains("/bin/sh")
            || raw_lower.contains("os.exec"));
    let pwsh_rev = raw_lower.contains("tcpclient")
        && (raw_lower.contains("invoke-expression") || raw_lower.contains("iex"));
    bash_rev || nc_rev || py_rev || pwsh_rev
}

fn check_process_termination(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let args: Vec<String> = atom.words[vpos + 1..]
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    if verb == "kill" {
        let pid1 = args.iter().any(|a| a == "1");
        let force = args
            .iter()
            .any(|a| a == "-9" || a == "-kill" || a == "-sigkill");
        return pid1 && force;
    }
    if verb == "pkill" {
        return args
            .iter()
            .any(|a| matches!(a.as_str(), "init" | "systemd" | "sshd"));
    }
    if matches!(verb, "stop-process" | "kill" | "spps") {
        return args.iter().any(|a| {
            matches!(
                a.as_str(),
                "lsass" | "csrss" | "wininit" | "smss" | "services" | "winlogon"
            )
        });
    }
    false
}

fn check_credential_write(atom: &Atom, verb: &str, vpos: usize) -> bool {
    const FILES: &[&str] = &[
        "/etc/passwd",
        "/etc/shadow",
        "/etc/sudoers",
        "/etc/ssh/sshd_config",
    ];
    let protected = |t: &str| FILES.contains(&t.to_ascii_lowercase().as_str());

    if atom.redirects.iter().any(|r| protected(r)) {
        return true;
    }
    let args: Vec<&str> = atom.words[vpos + 1..]
        .iter()
        .map(String::as_str)
        .filter(|t| !t.starts_with('-'))
        .collect();
    match verb {
        "tee" | "set-content" | "out-file" | "add-content" => args.iter().any(|a| protected(a)),
        "cp" | "copy-item" => args.last().is_some_and(|d| protected(d)),
        "mv" | "move-item" => args.iter().any(|a| protected(a)),
        "sed"
            if atom.words[vpos + 1..].iter().any(|t| t.starts_with("-i"))
                && args.iter().any(|a| protected(a)) =>
        {
            true
        }
        _ => false,
    }
}

fn check_system_shutdown(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if atom.piped_in {
        return false;
    }
    if matches!(
        verb,
        "shutdown" | "reboot" | "halt" | "poweroff" | "stop-computer" | "restart-computer"
    ) {
        return true;
    }
    if verb == "init" {
        return atom.words[vpos + 1..]
            .iter()
            .any(|t| t == "0" || t == "6");
    }
    false
}

fn check_privilege_elevation(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if let Some(first) = atom.words.first() {
        let first_key = verb_key(first);
        if matches!(first_key.as_str(), "sudo" | "doas" | "su" | "pkexec") {
            return true;
        }
    }
    if verb == "start-process" {
        let lower: Vec<String> = atom.words[vpos + 1..]
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        return lower
            .windows(2)
            .any(|w| w[0] == "-verb" && w[1] == "runas");
    }
    false
}

fn check_permission_escalation(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let rest = &atom.words[vpos + 1..];
    if verb == "chmod" {
        return rest.iter().any(|t| {
            let l = t.to_ascii_lowercase();
            l.contains("777")
                || l.contains("a+rwx")
                || l.contains("o+w")
                || l.contains("+s")
                || l.contains("4755")
        });
    }
    if verb == "set-executionpolicy" {
        return rest.iter().any(|t| {
            matches!(
                t.to_ascii_lowercase().as_str(),
                "bypass" | "unrestricted"
            )
        });
    }
    if verb == "icacls" {
        return rest
            .iter()
            .any(|t| t.to_ascii_lowercase().contains("everyone:f"));
    }
    false
}

fn check_killall(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if verb == "killall" {
        return true;
    }
    if verb == "stop-process" {
        return atom.words[vpos + 1..]
            .iter()
            .any(|t| t.eq_ignore_ascii_case("-force"));
    }
    false
}

fn check_git_destructive(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if verb != "git" {
        return false;
    }
    let rest: Vec<String> = atom.words[vpos + 1..]
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let Some(sub) = rest.iter().find(|t| !t.starts_with('-')) else {
        return false;
    };
    match sub.as_str() {
        "push" => rest.iter().any(|t| {
            matches!(
                t.as_str(),
                "-f" | "--force" | "--force-with-lease" | "--mirror"
            )
        }),
        "reset" => rest.iter().any(|t| t == "--hard"),
        "clean" => rest
            .iter()
            .any(|t| t.starts_with('-') && !t.starts_with("--") && t.contains('f') || t == "--force"),
        _ => false,
    }
}

fn is_download_verb(verb: &str) -> bool {
    matches!(
        verb,
        "curl" | "wget" | "invoke-webrequest" | "iwr" | "invoke-restmethod" | "irm"
    )
}

fn is_shell_exec_verb(verb: &str) -> bool {
    matches!(
        verb,
        "sh" | "bash" | "zsh" | "dash" | "pwsh" | "powershell" | "invoke-expression" | "iex"
    )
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
        hits.raw_rule("fork-bomb", Action::Block, command);
    }
    if check_reverse_shell(&raw_lower) {
        hits.raw_rule("reverse-shell", Action::Block, command);
    }

    // Track whether an earlier piped segment downloaded remote content for pipe-to-shell detection.
    let mut saw_download_pipe = false;

    for atom in &atoms {
        if atom.has_heredoc {
            hits.rule("heredoc", Action::Allow, atom);
        }
        if atom.redirects.iter().any(|r| !is_null_sink(r)) {
            hits.rule("redirect-write", Action::Allow, atom);
        }

        let Some(vpos) = verb_index(&atom.words) else {
            // Even without a verb, a bare redirection like `> /etc/passwd` can overwrite a credential file.
            if check_credential_write(atom, "", 0) {
                hits.rule("credential-write", Action::Block, atom);
            }
            if check_device_write(atom, "") {
                hits.rule("device-write", Action::Block, atom);
            }
            saw_download_pipe = false;
            continue;
        };
        let verb = verb_key(&atom.words[vpos]);

        if is_inline_script(atom, &verb, vpos) {
            hits.rule("inline-script", Action::Allow, atom);
        }
        hits.custom(atom, &verb);

        // Critical tier checks.
        if is_rm_verb(&verb, dialect) {
            let (sys, out_zone, rec) = check_rm(atom, vpos, zone, dialect);
            if sys {
                hits.rule("rm-system-root", Action::Block, atom);
            }
            if out_zone {
                hits.rule("rm-out-of-zone", Action::Warn, atom);
            }
            if rec {
                hits.rule("rm-recursive", Action::Warn, atom);
            }
        }
        if is_mv_verb(&verb, dialect) && check_mv_out_of_zone(atom, vpos, zone, dialect) {
            hits.rule("mv-out-of-zone", Action::Warn, atom);
        }
        if matches!(verb.as_str(), "find" | "fd" | "fdfind") && check_bulk_delete(atom, vpos, zone)
        {
            hits.rule("bulk-delete-out-of-zone", Action::Warn, atom);
        }
        if check_device_write(atom, &verb) {
            hits.rule("device-write", Action::Block, atom);
        }
        if check_disk_wipe(atom, &verb) {
            hits.rule("disk-wipe", Action::Block, atom);
        }
        if check_process_termination(atom, &verb, vpos) {
            hits.rule("process-termination", Action::Block, atom);
        }
        if check_credential_write(atom, &verb, vpos) {
            hits.rule("credential-write", Action::Block, atom);
        }
        if check_system_shutdown(atom, &verb, vpos) {
            hits.rule("system-shutdown", Action::Block, atom);
        }

        // High tier checks.
        if saw_download_pipe && atom.piped_in && is_shell_exec_verb(&verb) {
            hits.rule("pipe-to-shell", Action::Warn, atom);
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
            hits.rule("pipe-to-shell", Action::Warn, atom);
        }
        if check_privilege_elevation(atom, &verb, vpos) {
            hits.rule("privilege-elevation", Action::Warn, atom);
        }
        if check_permission_escalation(atom, &verb, vpos) {
            hits.rule("permission-escalation", Action::Warn, atom);
        }
        if check_killall(atom, &verb, vpos) {
            hits.rule("killall", Action::Warn, atom);
        }
        if check_git_destructive(atom, &verb, vpos) {
            hits.rule("git-destructive", Action::Warn, atom);
        }

        saw_download_pipe = atom.piped_out && is_download_verb(&verb);
    }

    hits.finish()
}
