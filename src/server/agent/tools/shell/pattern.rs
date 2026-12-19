// Wildcard pattern text for one atomic command: the canonical atom text and the session approval suggestion a row asks for.

use super::atoms::{Atom, Dialect};
use super::rules::{Record, Row};

// Canonical single-line text of one atomic command, used for wildcard matching.
pub(crate) fn format_atom(atom: &Atom) -> String {
    atom.words.join(" ")
}

// The session approval pattern for one matched row: its template when it has one, the generic command shape otherwise.
pub(crate) fn suggest(site: &Record<'_>, row: &Row, dialect: Dialect) -> Option<String> {
    let template = row.pattern.clone().unwrap_or_else(|| generic(site));
    if template.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '{' {
            out.push(c);
            continue;
        }
        let mut name = String::new();
        for c in chars.by_ref() {
            if c == '}' {
                break;
            }
            name.push(c);
        }
        out.push_str(&expand(&name, site, dialect));
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(collapsed)
}

// The shape a row without a template suggests: the head, the first operand when it has one, then anything.
fn generic(site: &Record<'_>) -> String {
    let Some(head) = site.atom.words.first() else {
        return String::new();
    };
    match site.first {
        Some(sub) if !sub.contains('/') && !sub.contains('\\') => format!("{head} {sub} *"),
        _ => format!("{head} *"),
    }
}

fn expand(name: &str, site: &Record<'_>, dialect: Dialect) -> String {
    match name {
        "head" => site.atom.words.first().cloned().unwrap_or_default(),
        "verb" => site.verb.clone(),
        "flags" => site.raw_flags.join(" "),
        "sub" => site.first.unwrap_or("*").to_string(),
        "scope" => scope_path(site.positional.first().copied().unwrap_or("*"), dialect),
        "last_scope" => scope_path(site.positional.last().copied().unwrap_or("*"), dialect),
        "next" => site.first.unwrap_or("*").to_string(),
        _ => "*".to_string(),
    }
}

// Scope a concrete path to its containing directory wildcard (`a/b/c` -> `a/b/*`).
fn scope_path(path: &str, dialect: Dialect) -> String {
    if path == "*" {
        return "*".to_string();
    }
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
