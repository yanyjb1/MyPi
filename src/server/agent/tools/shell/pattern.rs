// Wildcard pattern text for one atomic command: the canonical atom text and the session approval suggestion a row asks for.

use super::atoms::{Atom, Dialect};
use super::cwd::{self, Cwd};
use super::rules::{Record, Row, verb_index};

// Canonical single-line text of one atomic command, used for wildcard matching.
pub(crate) fn format_atom(atom: &Atom) -> String {
    atom.words.join(" ")
}

// Canonical single-line text with literal operand paths resolved against the atom's effective cwd.
pub(crate) fn format_site_paths(site: &Record<'_>) -> String {
    let Some(vpos) = verb_index(&site.atom.words, site.table) else {
        return format_atom(site.atom);
    };
    let grammar = site.table.grammar(&site.verb);
    let mut out: Vec<String> = site.atom.words[..=vpos].to_vec();
    let mut after_sep = false;
    let mut skip_value = false;
    for word in &site.atom.words[vpos + 1..] {
        if skip_value {
            out.push(word.clone());
            skip_value = false;
            continue;
        }
        if !after_sep && word == "--" {
            after_sep = true;
            out.push(word.clone());
            continue;
        }
        if !after_sep && word.starts_with('-') && word.len() > 1 {
            out.push(word.clone());
            skip_value = grammar.is_some_and(|g| g.takes(word));
            continue;
        }
        let normalized = resolve_target(word, &site.dir).unwrap_or_else(|| word.clone());
        out.push(normalized);
    }
    out.join(" ")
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
        out.push_str(&expand(&name, site, dialect)?);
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

fn expand(name: &str, site: &Record<'_>, dialect: Dialect) -> Option<String> {
    match name {
        "head" => Some(site.atom.words.first().cloned().unwrap_or_default()),
        "verb" => Some(site.verb.clone()),
        "flags" => Some(site.raw_flags.join(" ")),
        "sub" => Some(site.first.unwrap_or("*").to_string()),
        "scope" => {
            let raw = site.positional.first().copied()?;
            let abs = resolve_target(raw, &site.dir)?;
            let scoped = scope_path(&abs, dialect);
            (scoped != "*").then_some(scoped)
        }
        "last_scope" => {
            let raw = site.positional.last().copied()?;
            let abs = resolve_target(raw, &site.dir)?;
            let scoped = scope_path(&abs, dialect);
            (scoped != "*").then_some(scoped)
        }
        "next" => Some(site.first.unwrap_or("*").to_string()),
        _ => Some("*".to_string()),
    }
}

// Resolve a literal operand path against the effective cwd; returns `None` when tainted or dynamic.
fn resolve_target(raw: &str, dir: &Cwd) -> Option<String> {
    if raw.is_empty()
        || raw == "*"
        || raw.starts_with('-')
        || raw.starts_with('~')
        || raw.contains(['$', '`', '('])
    {
        return None;
    }
    let abs = match dir {
        Cwd::Known(base) => cwd::resolve_lexical(base, raw),
        Cwd::Tainted if cwd::is_absolute(raw) => {
            cwd::resolve_lexical(std::path::Path::new("/"), raw)
        }
        Cwd::Tainted => return None,
    };
    Some(abs.to_string_lossy().into_owned())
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
