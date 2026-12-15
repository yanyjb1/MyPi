// Wildcard pattern generation and glob matching for session-scoped command approvals.

use super::atoms::{Atom, Dialect};

// Canonical single-line text of one atomic command, used for wildcard matching.
pub(crate) fn format_atom(atom: &Atom) -> String {
    atom.words.join(" ")
}

// Suggest a focused wildcard pattern for an atomic command that triggered a warn-tier rule.
pub(crate) fn suggest(atom: &Atom, rule_id: &str, dialect: Dialect) -> Option<String> {
    if atom.words.is_empty() {
        return matches!(rule_id, "heredoc" | "redirect-write").then(|| rule_id.to_string());
    }
    let head = atom.words[0].as_str();
    let head_lower = head.to_ascii_lowercase();

    match rule_id {
        "privilege-elevation" => suggest_privilege(&atom.words, &head_lower),
        "rm-out-of-zone" | "rm-recursive" => suggest_rm(&atom.words, dialect),
        "mv-out-of-zone" => suggest_mv(&atom.words),
        "bulk-delete-out-of-zone" => suggest_bulk_delete(&atom.words),
        "permission-escalation" => suggest_permission(&atom.words),
        "pipe-to-shell" => Some(format!("{head} *")),
        "git-destructive" => suggest_git(&atom.words),
        "heredoc" | "redirect-write" => Some(rule_id.to_string()),
        _ => suggest_generic(&atom.words),
    }
}

// `git reset --hard` -> `git reset *`; `git -C sub reset --hard` -> `git * reset *`.
fn suggest_git(words: &[String]) -> Option<String> {
    let head = words.first()?;
    let mut idx = 1usize;
    while idx < words.len() {
        let w = words[idx].as_str();
        if matches!(
            w,
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--exec-path"
        ) {
            idx += 2;
            continue;
        }
        if w.starts_with('-') {
            idx += 1;
            continue;
        }
        return if idx == 1 {
            Some(format!("{head} {w} *"))
        } else {
            Some(format!("{head} * {w} *"))
        };
    }
    Some(format!("{head} *"))
}

// `sudo systemctl status nginx` -> `sudo systemctl *`; `sudo -u root apt update` -> `sudo * apt *`.
fn suggest_privilege(words: &[String], head_lower: &str) -> Option<String> {
    let head = words.first()?;
    if matches!(head_lower, "sudo" | "doas" | "pkexec") {
        let mut idx = 1usize;
        while idx < words.len() {
            let w = words[idx].as_str();
            if w == "--" {
                idx += 1;
                break;
            }
            if w.starts_with('-') {
                // Skip option value for flags known to take an argument (`-u user`, `-g group`, `-C fd`).
                if matches!(w, "-u" | "-g" | "-C" | "-h" | "-p" | "-r" | "-t" | "-T") {
                    idx += 2;
                } else {
                    idx += 1;
                }
                continue;
            }
            break;
        }
        if let Some(sub) = words.get(idx) {
            if idx == 1 {
                return Some(format!("{head} {sub} *"));
            }
            return Some(format!("{head} * {sub} *"));
        }
        return Some(format!("{head} *"));
    }
    suggest_generic(words)
}

// Keep the command head and scope the target path to its directory (`rm -rf /tmp/build/a` -> `rm -rf /tmp/build/*`).
fn suggest_rm(words: &[String], dialect: Dialect) -> Option<String> {
    let head = words.first()?;
    let mut flags: Vec<&str> = Vec::new();
    let mut targets: Vec<&str> = Vec::new();
    let mut after_sep = false;
    for w in &words[1..] {
        if !after_sep && w == "--" {
            after_sep = true;
            continue;
        }
        if !after_sep && w.starts_with('-') {
            flags.push(w.as_str());
            continue;
        }
        targets.push(w.as_str());
    }
    let prefix = if flags.is_empty() {
        head.clone()
    } else {
        format!("{head} {}", flags.join(" "))
    };
    let Some(first_target) = targets.first() else {
        return Some(format!("{prefix} *"));
    };
    let scoped = scope_path(first_target, dialect);
    Some(format!("{prefix} {scoped}"))
}

// `mv target/app /opt/myapp/app` -> `mv * /opt/myapp/*`.
fn suggest_mv(words: &[String]) -> Option<String> {
    let head = words.first()?;
    let paths: Vec<&str> = words[1..]
        .iter()
        .filter(|w| !w.starts_with('-'))
        .map(String::as_str)
        .collect();
    if let Some(dest) = paths.last() {
        let scoped = scope_path(dest, Dialect::Posix);
        return Some(format!("{head} * {scoped}"));
    }
    Some(format!("{head} *"))
}

// `find /tmp/build -name '*.o' -delete` -> `find /tmp/build *`.
fn suggest_bulk_delete(words: &[String]) -> Option<String> {
    let head = words.first()?;
    if let Some(root) = words[1..].iter().find(|w| !w.starts_with('-')) {
        return Some(format!("{head} {root} *"));
    }
    Some(format!("{head} *"))
}

// `chmod 777 scripts/run.sh` -> `chmod 777 *`.
fn suggest_permission(words: &[String]) -> Option<String> {
    let head = words.first()?;
    if let Some(mode) = words[1..].iter().find(|w| !w.starts_with('-')) {
        return Some(format!("{head} {mode} *"));
    }
    Some(format!("{head} *"))
}

fn suggest_generic(words: &[String]) -> Option<String> {
    let head = words.first()?;
    if words.len() == 1 {
        return Some(head.clone());
    }
    if let Some(second) = words.get(1)
        && !second.starts_with('-')
        && !second.contains('/')
        && !second.contains('\\')
    {
        return Some(format!("{head} {second} *"));
    }
    Some(format!("{head} *"))
}

// Scope a concrete path to its containing directory wildcard (`a/b/c` -> `a/b/*`).
fn scope_path(path: &str, dialect: Dialect) -> String {
    let sep = if matches!(dialect, Dialect::Pwsh) && path.contains('\\') {
        '\\'
    } else {
        '/'
    };
    let trimmed = path.trim_end_matches(sep);
    match trimmed.rfind(sep) {
        Some(0) => format!("{sep}*"),
        Some(pos) => format!("{}{sep}*", &trimmed[..pos]),
        None => "*".to_string(),
    }
}
