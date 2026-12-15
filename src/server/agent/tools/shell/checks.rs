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
    let tmp = std::env::temp_dir();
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

pub(super) fn check_privilege_elevation(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if let Some(first) = atom.words.first()
        && matches!(verb_key(first).as_str(), "sudo" | "doas" | "su" | "pkexec")
    {
        return true;
    }
    verb == "start-process"
        && atom.words[vpos + 1..]
            .windows(2)
            .any(|w| w[0].eq_ignore_ascii_case("-verb") && w[1].eq_ignore_ascii_case("runas"))
}

pub(super) fn check_permission_escalation(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let rest = &atom.words[vpos + 1..];
    match verb {
        "chmod" => rest.iter().any(|t| {
            let l = t.to_ascii_lowercase();
            l.contains("777")
                || l.contains("a+rwx")
                || l.contains("o+w")
                || l.contains("+s")
                || l.contains("4755")
        }),
        "set-executionpolicy" => rest
            .iter()
            .any(|t| t.eq_ignore_ascii_case("bypass") || t.eq_ignore_ascii_case("unrestricted")),
        "icacls" => rest
            .iter()
            .any(|t| t.to_ascii_lowercase().contains("everyone:f")),
        _ => false,
    }
}

pub(super) fn check_killall(atom: &Atom, verb: &str, vpos: usize) -> bool {
    verb == "killall"
        || (verb == "stop-process"
            && atom.words[vpos + 1..]
                .iter()
                .any(|t| t.eq_ignore_ascii_case("-force")))
}

// Locate the git subcommand index while skipping global flags like `-C <dir>` or `-c <k=v>`.
fn git_subcommand_index(words: &[String], vpos: usize) -> Option<usize> {
    let mut i = vpos + 1;
    while i < words.len() {
        let w = words[i].as_str();
        if matches!(
            w,
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--exec-path"
        ) {
            i += 2;
            continue;
        }
        if w.starts_with('-') {
            i += 1;
            continue;
        }
        return Some(i);
    }
    None
}

pub(super) fn check_git_destructive(atom: &Atom, verb: &str, vpos: usize) -> bool {
    if verb != "git" {
        return false;
    }
    let Some(sidx) = git_subcommand_index(&atom.words, vpos) else {
        return false;
    };
    let sub = atom.words[sidx].to_ascii_lowercase();
    let args = &atom.words[sidx + 1..];
    match sub.as_str() {
        "push" => args.iter().any(|t| {
            matches!(
                t.to_ascii_lowercase().as_str(),
                "-f" | "--force" | "--force-with-lease" | "--mirror"
            )
        }),
        "reset" => args.iter().any(|t| t.eq_ignore_ascii_case("--hard")),
        "clean" => args.iter().any(|t| {
            t.eq_ignore_ascii_case("--force")
                || (t.starts_with('-') && !t.starts_with("--") && t.contains('f'))
        }),
        "checkout" => {
            args.iter()
                .any(|t| t == "-f" || t.eq_ignore_ascii_case("--force"))
                || args
                    .iter()
                    .position(|t| t == "--")
                    .is_some_and(|p| p + 1 < args.len())
        }
        "restore" => !args
            .iter()
            .any(|t| t == "-S" || t.eq_ignore_ascii_case("--staged")),
        "branch" => args.iter().any(|t| t == "-D"),
        "stash" => args
            .first()
            .is_some_and(|t| t.eq_ignore_ascii_case("drop") || t.eq_ignore_ascii_case("clear")),
        "filter-branch" => true,
        _ => false,
    }
}

pub(super) fn check_network_exfil(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let rest = &atom.words[vpos + 1..];
    match verb {
        "curl" => {
            let has_upload = rest.iter().any(|a| {
                matches!(
                    a.as_str(),
                    "-d" | "--data"
                        | "--data-raw"
                        | "--data-binary"
                        | "--data-urlencode"
                        | "-F"
                        | "--form"
                        | "-T"
                        | "--upload-file"
                ) || a.starts_with("--data=")
                    || a.starts_with("--form=")
                    || a.starts_with("--upload-file=")
            });
            let has_post_put = rest.windows(2).any(|w| {
                (w[0] == "-X" || w[0] == "--request")
                    && (w[1].eq_ignore_ascii_case("post")
                        || w[1].eq_ignore_ascii_case("put")
                        || w[1].eq_ignore_ascii_case("patch")
                        || w[1].eq_ignore_ascii_case("delete"))
            });
            has_upload || has_post_put
        }
        "wget" => rest.iter().any(|a| {
            let l = a.to_ascii_lowercase();
            l.starts_with("--post-data")
                || l.starts_with("--post-file")
                || l.starts_with("--body-file")
                || l == "--method=post"
                || l == "--method=put"
        }),
        "scp" | "sftp" => true,
        "rsync" => rest.iter().any(|a| {
            !a.starts_with('-')
                && a.contains(':')
                && !(a.len() >= 2
                    && a.as_bytes()[0].is_ascii_alphabetic()
                    && a.as_bytes()[1] == b':')
        }),
        _ => false,
    }
}

pub(super) fn check_system_service(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let rest = &atom.words[vpos + 1..];
    match verb {
        "systemctl" => rest.iter().any(|a| {
            matches!(
                a.to_ascii_lowercase().as_str(),
                "start"
                    | "stop"
                    | "restart"
                    | "reload"
                    | "enable"
                    | "disable"
                    | "mask"
                    | "unmask"
                    | "daemon-reload"
            )
        }),
        "service"
        | "launchctl"
        | "rc-service"
        | "iptables"
        | "ip6tables"
        | "ufw"
        | "nft"
        | "firewall-cmd"
        | "set-service"
        | "stop-service"
        | "start-service"
        | "restart-service"
        | "register-scheduledtask"
        | "unregister-scheduledtask" => true,
        "crontab" => !rest.iter().any(|a| a == "-l"),
        "sysctl" => rest.iter().any(|a| a == "-w" || a.contains('=')),
        _ => false,
    }
}

pub(super) fn check_container_privileged(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let rest = &atom.words[vpos + 1..];
    match verb {
        "docker" | "podman" => {
            let sub = rest
                .iter()
                .find(|a| !a.starts_with('-'))
                .map(String::as_str);
            if matches!(sub, Some("run" | "create" | "exec")) {
                return rest.iter().any(|a| {
                    let l = a.to_ascii_lowercase();
                    l == "--privileged"
                        || l == "--pid=host"
                        || l == "--net=host"
                        || l == "--network=host"
                        || l.contains("docker.sock")
                        || l.starts_with("/:/")
                });
            }
            if matches!(sub, Some("system" | "volume")) {
                return rest.iter().any(|a| a.eq_ignore_ascii_case("prune"));
            }
            false
        }
        "kubectl" => rest.iter().any(|a| {
            matches!(
                a.to_ascii_lowercase().as_str(),
                "delete" | "drain" | "cordon"
            )
        }),
        _ => false,
    }
}

pub(super) fn check_global_install(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let rest = &atom.words[vpos + 1..];
    match verb {
        "apt" | "apt-get" | "dnf" | "yum" | "zypper" | "apk" | "brew" | "choco" | "winget"
        | "scoop" => rest.iter().any(|a| {
            matches!(
                a.to_ascii_lowercase().as_str(),
                "install"
                    | "add"
                    | "remove"
                    | "del"
                    | "purge"
                    | "uninstall"
                    | "upgrade"
                    | "dist-upgrade"
                    | "full-upgrade"
            )
        }),
        "pacman" => rest
            .iter()
            .any(|a| a.starts_with("-S") || a.starts_with("-R") || a.starts_with("-U")),
        "npm" | "pnpm" | "yarn" => rest
            .iter()
            .any(|a| a == "-g" || a.eq_ignore_ascii_case("--global") || a == "global"),
        "pip" | "pip3" => rest.iter().any(|a| {
            a.eq_ignore_ascii_case("--break-system-packages") || a.eq_ignore_ascii_case("--user")
        }),
        "cargo" => rest.first().is_some_and(|a| {
            a.eq_ignore_ascii_case("install") || a.eq_ignore_ascii_case("uninstall")
        }),
        _ => false,
    }
}

pub(super) fn check_credential_access(atom: &Atom, vpos: usize) -> bool {
    if vpos >= atom.words.len() {
        return false;
    }
    atom.words[vpos + 1..].iter().any(|w| {
        let l = w.to_ascii_lowercase();
        l.contains(".ssh/id_")
            || l.contains(".ssh\\id_")
            || l.contains(".aws/credentials")
            || l.contains(".aws\\credentials")
            || l.contains(".gnupg/")
            || l.contains(".gnupg\\")
            || l == "/etc/shadow"
            || l.ends_with("/.netrc")
            || l.ends_with("/.npmrc")
            || l.ends_with("/.pypirc")
    })
}

// Opt-in detectors (default `Allow`, configurable in `audit.json`).
pub(super) fn is_inline_script(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let args = &atom.words[vpos + 1..];
    match verb {
        "eval" | "iex" | "invoke-expression" => !args.is_empty(),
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

pub(super) fn is_in_place_edit(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let args = &atom.words[vpos + 1..];
    match verb {
        "sed" => args
            .iter()
            .any(|a| a == "-i" || a.starts_with("-i") || a.starts_with("--in-place")),
        "perl" => args.iter().any(|a| {
            a == "-i"
                || a.starts_with("-i")
                || (a.starts_with('-') && !a.starts_with("--") && a.contains('i'))
        }),
        "awk" | "gawk" => args.windows(2).any(|w| w[0] == "-i" && w[1] == "inplace"),
        "tee" | "set-content" | "add-content" | "out-file" => true,
        _ => false,
    }
}

pub(super) fn is_network_download(atom: &Atom, verb: &str, vpos: usize) -> bool {
    is_download_verb(verb)
        || verb == "ssh"
        || (verb == "git"
            && git_subcommand_index(&atom.words, vpos)
                .is_some_and(|i| atom.words[i].eq_ignore_ascii_case("clone")))
}

pub(super) fn is_background_job(atom: &Atom, verb: &str) -> bool {
    matches!(
        verb,
        "nohup" | "setsid" | "disown" | "screen" | "tmux" | "start-job"
    ) || atom
        .words
        .first()
        .is_some_and(|w| matches!(verb_key(w).as_str(), "nohup" | "setsid"))
}

pub(super) fn is_env_dump(atom: &Atom, verb: &str, vpos: usize) -> bool {
    let args = &atom.words[vpos + 1..];
    match verb {
        "printenv" => true,
        "env" => args.is_empty(),
        "export" => args.is_empty() || args.iter().any(|a| a == "-p"),
        "get-childitem" | "gci" | "ls" | "dir" => args
            .iter()
            .any(|a| a.to_ascii_lowercase().starts_with("env:")),
        _ => false,
    }
}
