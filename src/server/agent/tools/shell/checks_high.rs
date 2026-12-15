// High-tier and opt-in rule detectors for POSIX and PowerShell atomic commands.

use super::atoms::Atom;
use super::checks::{is_download_verb, verb_key};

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
