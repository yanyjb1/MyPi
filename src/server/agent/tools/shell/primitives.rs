// Pure shell facts the rule data names by string: verb identity, path zones, and globbing.

use std::path::{Component, Path, PathBuf};

// Strip directory prefix and `.exe` suffix from a command name and lowercase it.
pub(crate) fn verb_key(word: &str) -> String {
    let base = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let lower = base.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

// Whether a target path escapes both licensed zones (the session workspace and the system temp dir).
pub(crate) fn escapes_zone(target: &str, zone: &Path) -> bool {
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

// Whether a target names a founder path of the machine, matched bare or with one trailing separator.
pub(crate) fn is_system_root(target: &str, roots: &[String]) -> bool {
    let tl = target.to_ascii_lowercase();
    let trimmed = tl.trim_end_matches(['/', '\\']);
    roots
        .iter()
        .any(|r| r.eq_ignore_ascii_case(&tl) || r.eq_ignore_ascii_case(trimmed))
}

// `*` matches any run of characters, `?` one character; the whole text must be covered.
pub(crate) fn glob(pattern: &str, text: &str, ci: bool) -> bool {
    let pat: Vec<char> = if ci {
        pattern.to_ascii_lowercase().chars().collect()
    } else {
        pattern.chars().collect()
    };
    let body: Vec<char> = if ci {
        text.to_ascii_lowercase().chars().collect()
    } else {
        text.chars().collect()
    };
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_p: Option<usize> = None;
    let mut star_t = 0usize;
    while ti < body.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == body[ti]) {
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
