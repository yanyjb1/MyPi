// The effective working directory a command line runs in, and how a path target resolves against it and crosses the licensed zones.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use super::atoms::Dialect;

static TEMP_ROOTS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

fn temp_roots() -> &'static (PathBuf, PathBuf) {
    TEMP_ROOTS.get_or_init(|| {
        let tmp = crate::platform::env::temp_dir();
        let canon = crate::platform::env::canonicalize(&tmp).unwrap_or_else(|_| tmp.clone());
        (tmp, canon)
    })
}

fn is_home_ref(lower: &str) -> bool {
    matches!(
        lower,
        "~" | "$home" | "${home}" | "$env:userprofile" | "%userprofile%"
    ) || lower.starts_with("~/")
        || lower.starts_with("~\\")
        || lower.starts_with("$home/")
        || lower.starts_with("${home}/")
}

// The directory a command acts in: a known path, or one a static reader cannot pin down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cwd {
    Known(PathBuf),
    Tainted,
}

// The directory a command line starts in: the session's canonicalized workspace.
pub(crate) fn start(zone: &Path) -> Cwd {
    Cwd::Known(zone.to_path_buf())
}

// Update the effective directory after one atom runs; only directory-changing verbs move it.
pub(crate) fn advance(verb: &str, args: &[&str], dialect: Dialect, current: &Cwd) -> Cwd {
    let chdir = match dialect {
        Dialect::Posix => matches!(verb, "cd" | "chdir" | "pushd" | "popd"),
        Dialect::Pwsh => matches!(
            verb,
            "cd" | "chdir"
                | "set-location"
                | "sl"
                | "push-location"
                | "pushd"
                | "pop-location"
                | "popd"
        ),
    };
    if !chdir {
        return current.clone();
    }
    // `popd` / `pop-location` return to a stacked directory no static reader can follow.
    if matches!(verb, "popd" | "pop-location") {
        return Cwd::Tainted;
    }
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        return Cwd::Tainted; // a bare `cd` goes home
    };
    resolve_dir(target, current)
}

// A literal directory argument made absolute against the effective directory, or tainted when it cannot be.
fn resolve_dir(target: &str, current: &Cwd) -> Cwd {
    let t = target.to_ascii_lowercase();
    if t == "-"
        || is_home_ref(&t)
        || target.contains('$')
        || target.contains('`')
        || target.contains('(')
    {
        return Cwd::Tainted;
    }
    let base: PathBuf = match current {
        Cwd::Known(base) => base.clone(),
        Cwd::Tainted if is_absolute(target) => PathBuf::new(),
        Cwd::Tainted => return Cwd::Tainted,
    };
    Cwd::Known(resolve_lexical(&base, target))
}

// Whether a target path escapes both licensed zones (the session workspace and the system temp dir).
// A relative target is resolved against the effective directory first; a tainted directory flags it out.
pub(crate) fn escapes_zone(target: &str, cwd: &Cwd, zone: &Path) -> bool {
    if is_home_ref(&target.to_ascii_lowercase()) {
        return true;
    }
    let abs = match cwd {
        Cwd::Known(base) => resolve_lexical(base, target),
        Cwd::Tainted if is_absolute(target) => PathBuf::from(target),
        Cwd::Tainted => return true,
    };
    let resolved = crate::platform::env::canonicalize(&abs).unwrap_or(abs);
    let (tmp, tmp_canon) = temp_roots();
    let in_tmp = resolved.starts_with(tmp) || resolved.starts_with(tmp_canon);
    let is_tmp_root = resolved == *tmp || resolved == *tmp_canon;
    !(resolved.starts_with(zone) || (in_tmp && !is_tmp_root))
}

// Whether a target is an absolute path in either POSIX or Windows form.
pub(crate) fn is_absolute(target: &str) -> bool {
    target.starts_with('/')
        || target.starts_with('\\')
        || (target.len() >= 3
            && target.as_bytes()[0].is_ascii_alphabetic()
            && target.as_bytes()[1] == b':'
            && matches!(target.as_bytes()[2], b'\\' | b'/'))
}

// Resolve a literal path against a base directory into a lexical absolute path (no filesystem access).
pub(crate) fn resolve_lexical(base: &Path, target: &str) -> PathBuf {
    let abs = if is_absolute(target) {
        PathBuf::from(target)
    } else {
        base.join(target)
    };
    lexical_abs(&abs)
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
