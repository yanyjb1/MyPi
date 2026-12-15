// Concrete rule detectors for POSIX and PowerShell atomic commands, grouped by safety tier.

use std::path::{Component, Path, PathBuf};

use super::atoms::{Atom, Dialect};

// Strip directory prefix and `.exe` suffix from a command name and lowercase it.
pub(super) fn verb_key(word: &str) -> String {
    let base = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let lower = base.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

// Whether a target path escapes both licensed zones (the session workspace and the system temp dir).
pub(super) fn escapes_zone(target: &str, zone: &Path) -> bool {
    let t = target.to_ascii_lowercase();
    if matches!(
        t.as_str(),
        "~" | "$home" | "${home}" | "$env:userprofile" | "%userprofile%"
    ) || t.starts_with("~/")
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
        PathBuf::from(target)
    } else {
        zone.join(target)
    };
    let resolved = abs.canonicalize().unwrap_or_else(|_| lexical_abs(&abs));
    let tmp = crate::platform::env::temp_dir();
    let tmp_canon = tmp.canonicalize().unwrap_or_else(|_| tmp.clone());
    let in_tmp = resolved.starts_with(&tmp) || resolved.starts_with(&tmp_canon);
    let is_tmp_root = resolved == tmp || resolved == tmp_canon;
    !(resolved.starts_with(zone) || (in_tmp && !is_tmp_root))
}

fn lexical_abs(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Prefix(_) | Component::RootDir => out.push(c.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from("/")
    } else {
        out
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

pub(super) fn is_rm_verb(verb: &str, dialect: Dialect) -> bool {
    match dialect {
        Dialect::Posix => verb == "rm",
        Dialect::Pwsh => matches!(
            verb,
            "remove-item" | "ri" | "rm" | "del" | "erase" | "rd" | "rmdir"
        ),
    }
}

pub(super) fn is_mv_verb(verb: &str, dialect: Dialect) -> bool {
    match dialect {
        Dialect::Posix => verb == "mv",
        Dialect::Pwsh => matches!(verb, "move-item" | "mi" | "mv" | "move"),
    }
}

pub(super) fn is_download_verb(verb: &str) -> bool {
    matches!(
        verb,
        "curl" | "wget" | "invoke-webrequest" | "iwr" | "invoke-restmethod" | "irm"
    )
}

pub(super) fn is_shell_exec_verb(verb: &str) -> bool {
    matches!(
        verb,
        "sh" | "bash" | "zsh" | "dash" | "pwsh" | "powershell" | "invoke-expression" | "iex"
    )
}

// Collect positional path arguments and optional PowerShell value-flag paths, reporting whether a recursive flag appeared.
fn extract_path_args<'a>(
    atom: &'a Atom,
    vpos: usize,
    dialect: Dialect,
    pwsh_value_flags: &[&str],
) -> (Vec<&'a str>, bool) {
    let mut after_sep = false;
    let mut has_recursive = false;
    let mut targets: Vec<&'a str> = Vec::new();
    let mut i = vpos + 1;
    while i < atom.words.len() {
        let raw = atom.words[i].as_str();
        if !after_sep && raw == "--" {
            after_sep = true;
            i += 1;
            continue;
        }
        if !after_sep && raw.starts_with('-') {
            match dialect {
                Dialect::Posix => {
                    if raw.eq_ignore_ascii_case("--recursive")
                        || (!raw.starts_with("--") && (raw.contains('r') || raw.contains('R')))
                    {
                        has_recursive = true;
                    }
                }
                Dialect::Pwsh => {
                    let lower = raw.to_ascii_lowercase();
                    if lower == "-recurse" || lower == "-r" || lower.starts_with("-rec") {
                        has_recursive = true;
                    } else if pwsh_value_flags.contains(&lower.as_str())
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
    (targets, has_recursive)
}

// Classify rm / Remove-Item on one atom: (system_root, out_of_zone, recursive_in_zone).
pub(super) fn check_rm(
    atom: &Atom,
    vpos: usize,
    zone: &Path,
    dialect: Dialect,
) -> (bool, bool, bool) {
    let (targets, has_recursive) =
        extract_path_args(atom, vpos, dialect, &["-path", "-literalpath"]);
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

pub(super) fn check_mv_out_of_zone(
    atom: &Atom,
    vpos: usize,
    zone: &Path,
    dialect: Dialect,
) -> bool {
    let (paths, _) = extract_path_args(
        atom,
        vpos,
        dialect,
        &["-path", "-literalpath", "-destination"],
    );
    paths.len() >= 2 && paths.iter().any(|p| escapes_zone(p, zone))
}

pub(super) fn check_bulk_delete(atom: &Atom, vpos: usize, zone: &Path) -> bool {
    let rest = &atom.words[vpos + 1..];
    let split = rest
        .iter()
        .position(|t| t.starts_with('-'))
        .unwrap_or(rest.len());
    let root_escapes = rest[..split].iter().any(|r| escapes_zone(r, zone));
    if !root_escapes {
        return false;
    }
    let delete_action = rest.iter().any(|t| {
        t.eq_ignore_ascii_case("-delete")
            || t.eq_ignore_ascii_case("-execrm")
            || t.eq_ignore_ascii_case("-execdirrm")
            || t.eq_ignore_ascii_case("-xrm")
    });
    let exec_rm = rest.windows(2).any(|w| {
        (w[0].eq_ignore_ascii_case("-exec")
            || w[0].eq_ignore_ascii_case("-execdir")
            || w[0].eq_ignore_ascii_case("-x"))
            && (w[1].eq_ignore_ascii_case("rm") || w[1].to_ascii_lowercase().starts_with("rm,"))
    });
    delete_action || exec_rm
}

pub(super) fn check_device_write(atom: &Atom, verb: &str) -> bool {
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

pub(super) fn check_disk_wipe(atom: &Atom, verb: &str) -> bool {
    if matches!(verb, "shred" | "wipefs" | "sdelete") {
        return true;
    }
    verb == "dd"
        && atom.words.iter().any(|w| {
            w.eq_ignore_ascii_case("if=/dev/zero") || w.eq_ignore_ascii_case("if=/dev/urandom")
        })
}

pub(super) fn check_fork_bomb(raw_lower: &str) -> bool {
    let classic = raw_lower.contains(":(){ :|:&") || raw_lower.contains(":(){:|:&");
    let lang =
        (raw_lower.contains("perl") || raw_lower.contains("python") || raw_lower.contains("ruby"))
            && raw_lower.contains("fork")
            && raw_lower.contains("while")
            && raw_lower.contains('&');
    classic || lang
}

pub(super) fn check_reverse_shell(raw_lower: &str) -> bool {
    let bash_rev = raw_lower.contains("/dev/tcp/") && raw_lower.contains("bash");
    let nc_rev =
        (raw_lower.contains("nc ") || raw_lower.contains("ncat ") || raw_lower.contains("netcat "))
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

pub(super) fn check_process_termination(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let rest = &atom.words[vpos + 1..];
    if verb == "kill" {
        let pid1 = rest.iter().any(|a| a == "1");
        let force = rest.iter().any(|a| {
            a == "-9" || a.eq_ignore_ascii_case("-kill") || a.eq_ignore_ascii_case("-sigkill")
        });
        if pid1 && force {
            return true;
        }
    }
    if verb == "pkill" {
        return rest.iter().any(|a| {
            a.eq_ignore_ascii_case("init")
                || a.eq_ignore_ascii_case("systemd")
                || a.eq_ignore_ascii_case("sshd")
        });
    }
    if matches!(verb, "stop-process" | "kill" | "spps") {
        return rest.iter().any(|a| {
            matches!(
                a.to_ascii_lowercase().as_str(),
                "lsass" | "csrss" | "wininit" | "smss" | "services" | "winlogon"
            )
        });
    }
    false
}

pub(super) fn check_credential_write(atom: &Atom, verb: &str, vpos: usize) -> bool {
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
    if atom.words.is_empty() || vpos >= atom.words.len() {
        return false;
    }
    let rest = &atom.words[vpos + 1..];
    let args: Vec<&str> = rest
        .iter()
        .map(String::as_str)
        .filter(|t| !t.starts_with('-'))
        .collect();
    match verb {
        "tee" | "set-content" | "out-file" | "add-content" => args.iter().any(|a| protected(a)),
        "cp" | "copy-item" => args.last().is_some_and(|d| protected(d)),
        "mv" | "move-item" => args.iter().any(|a| protected(a)),
        "sed" => rest.iter().any(|t| t.starts_with("-i")) && args.iter().any(|a| protected(a)),
        _ => false,
    }
}

pub(super) fn check_system_shutdown(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if atom.piped_in {
        return false;
    }
    if matches!(
        verb,
        "shutdown" | "reboot" | "halt" | "poweroff" | "stop-computer" | "restart-computer"
    ) {
        return true;
    }
    verb == "init" && atom.words[vpos + 1..].iter().any(|t| t == "0" || t == "6")
}

fn is_history_or_log(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    l.ends_with("_history")
        || l.ends_with(".history")
        || l.ends_with("consolehost_history.txt")
        || l.starts_with("/var/log/")
}

pub(super) fn check_history_wipe(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if atom.redirects.iter().any(|r| is_history_or_log(r)) {
        return true;
    }
    if verb.is_empty() || vpos >= atom.words.len() {
        return false;
    }
    let rest = &atom.words[vpos + 1..];
    if verb == "clear-history" {
        return true;
    }
    if verb == "history" {
        return rest
            .iter()
            .any(|a| matches!(a.as_str(), "-c" | "-d" | "--clear"));
    }
    if matches!(
        verb,
        "rm" | "remove-item" | "ri" | "del" | "truncate" | "shred"
    ) {
        return rest.iter().any(|a| is_history_or_log(a));
    }
    false
}
