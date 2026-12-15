// Python's facts for the module graph: the project domain, packages as units, their members and exports.

use std::path::{Path, PathBuf};

use super::super::outline;
use super::{resolve, view};
use crate::server::agent::tools::fs::lang::ModuleGraph;
use crate::server::agent::tools::fs::lang::graph::{Decl, Domain, Loader, Unit};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges: resolve::edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    view: Some(view::view),
    admits: None,
};

// A marker that names a project outright.
const STRONG: &[&str] = &["pyproject.toml", "setup.cfg", "setup.py"];

// A marker that hints at a project without claiming one: a stray requirement file must not outrank the project root above it.
const WEAK: &[&str] = &["requirements.txt"];

// The guard a type-only import sits behind.
const TYPING: &[&str] = &["if TYPE_CHECKING", "if typing.TYPE_CHECKING"];

fn project_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let start = if loader.is_dir(path) {
        path
    } else {
        path.parent()?
    };
    let marked = |marks: &[&str]| {
        start
            .ancestors()
            .find(|dir| marks.iter().any(|mark| loader.is_file(&dir.join(mark))))
            .map(Path::to_path_buf)
    };
    marked(STRONG)
        .or_else(|| marked(WEAK))
        .or_else(|| {
            start
                .ancestors()
                .find(|dir| loader.entry(&dir.join(".git")).is_some())
                .map(Path::to_path_buf)
        })
        .or_else(|| Some(start.to_path_buf()))
}

// Whether a directory is a package: it holds an `__init__.py`.
pub(super) fn is_pkg(dir: &Path, loader: &Loader) -> bool {
    loader.is_file(&dir.join("__init__.py"))
}

// Whether a directory holds subpackages of its own, so a caller knows it is not a leaf.
pub(super) fn has_pkg(dir: &Path, loader: &Loader) -> bool {
    loader
        .entries(dir)
        .iter()
        .any(|entry| entry.dir && is_pkg(&entry.path, loader))
}

fn tree_of(root: &Path, loader: &Loader) -> PathBuf {
    let src = root.join("src");
    if has_pkg(&src, loader) {
        src
    } else {
        root.to_path_buf()
    }
}

pub(super) fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    let tree = tree_of(&root, loader);
    let tree = if tree == root && !has_marker(&root, loader) {
        loose_above(&path, &root, loader).unwrap_or(tree)
    } else {
        tree
    };
    Some(Domain { tree, root })
}

fn has_marker(dir: &Path, loader: &Loader) -> bool {
    STRONG
        .iter()
        .chain(WEAK)
        .any(|mark| loader.is_file(&dir.join(mark)))
}

fn loose_above(path: &Path, root: &Path, loader: &Loader) -> Option<PathBuf> {
    let mut dir = path.parent();
    while let Some(at) = dir {
        if !at.starts_with(root) {
            break;
        }
        if loose(at, loader).is_some() {
            return Some(at.to_path_buf());
        }
        if at == root {
            break;
        }
        dir = at.parent();
    }
    None
}

fn loose(dir: &Path, loader: &Loader) -> Option<PathBuf> {
    let holds = loader
        .entries(dir)
        .iter()
        .any(|entry| !entry.dir && (entry.name.ends_with(".py") || entry.name.ends_with(".pyi")));
    holds.then(|| dir.to_path_buf())
}

fn chain(path: &Path, tree: &Path, loader: &Loader) -> Option<Vec<String>> {
    let rel = path.strip_prefix(tree).ok()?;
    let mut parts: Vec<String> = rel
        .parent()
        .map(|dir| {
            dir.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    if loader.is_dir(path) {
        if let Some(name) = path.file_name() {
            parts.push(name.to_string_lossy().into_owned());
        }
    } else {
        let stem = rel.file_stem()?.to_string_lossy().into_owned();
        if stem != "__init__" {
            parts.push(stem);
        }
    }
    Some(parts)
}

fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    let dom = domain(&path, loader)?;
    let init = path.file_name().is_some_and(|name| name == "__init__.py");
    if !init && !loader.is_file(&path) {
        return None;
    }
    let place = if init {
        path.parent()?.to_path_buf()
    } else {
        path.clone()
    };
    let name = chain(&path, &dom.tree, loader).map(|parts| parts.join("."));
    let name = match name {
        Some(name) if !name.is_empty() => name,
        _ => path.file_stem()?.to_string_lossy().into_owned(),
    };
    Some(Unit {
        name,
        place,
        entry: Some(path),
    })
}

fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    if !loader.is_dir(&unit.place) {
        return Vec::new();
    }
    let Some(dom) = domain(&unit.place, loader) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in loader.entries(&unit.place).iter() {
        if entry.name == "__init__.py" || entry.name == "__pycache__" {
            continue;
        }
        let (place, tag) = if entry.dir {
            if !is_pkg(&entry.path, loader) {
                continue;
            }
            (entry.path.clone(), "pkg")
        } else if entry.name.ends_with(".py") || entry.name.ends_with(".pyi") {
            (entry.path.clone(), "mod")
        } else {
            continue;
        };
        let Some(parts) = chain(&place, &dom.tree, loader) else {
            continue;
        };
        out.push(Decl {
            unit: Unit {
                name: parts.join("."),
                entry: Some(if entry.dir {
                    place.join("__init__.py")
                } else {
                    place.clone()
                }),
                place,
            },
            line: None,
            from: None,
            tags: vec![tag.to_string()],
        });
    }
    out
}

fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let scanned = outline::strip(&text);
    if let Some(names) = all_names(&text, &scanned) {
        return names;
    }
    let mut out: Vec<String> = Vec::new();
    let init = path.file_name().is_some_and(|name| name == "__init__.py");
    for at in top_statements(&scanned) {
        let folded = fold(&scanned, at);
        if let Some((name, _)) = defined(&folded) {
            if !name.starts_with('_') {
                let line = signature(&folded);
                if !out.contains(&line) {
                    out.push(line);
                }
            }
            continue;
        }
        if init {
            continue;
        }
        if let Some(name) = constant(&folded)
            && !out.contains(&name)
        {
            out.push(name);
        }
    }
    if init {
        for name in forwarded(&scanned) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

// The names a top-level `__all__` lists, when its value is written out as string literals.
pub(super) fn all_names(text: &str, scanned: &outline::Code) -> Option<Vec<String>> {
    let at = top_statements(scanned).into_iter().find(|at| {
        let folded = fold(scanned, *at);
        let Some(rest) = folded.strip_prefix("__all__") else {
            return false;
        };
        if rest
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            return false;
        }
        let Some((_, right)) = rest.split_once('=') else {
            return false;
        };
        !right.starts_with('=')
    })?;
    let mut end = at;
    while end + 1 < scanned.len() && scanned.carried(end + 1) {
        end += 1;
    }
    let raw: Vec<&str> = text.lines().collect();
    let mut parts: Vec<String> = Vec::new();
    for line in at..=end {
        if let Some(src) = raw.get(line) {
            parts.push(strip_comment(src).trim().to_string());
        }
    }
    let joined = parts.join(" ");
    let body = joined.split_once('=')?.1.trim();
    let inner = body
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .or_else(|| {
            body.strip_prefix('(')
                .and_then(|rest| rest.strip_suffix(')'))
        })?;
    let mut out: Vec<String> = Vec::new();
    let mut rest = inner;
    while let Some(pos) = rest.find(['"', '\'']) {
        if rest[..pos].contains(['+', '*', '[']) {
            return None;
        }
        let quote = rest[pos..].chars().next()?;
        let tail = &rest[pos + quote.len_utf8()..];
        let close = tail.find(quote)?;
        out.push(tail[..close].to_string());
        rest = &tail[close + quote.len_utf8()..];
    }
    if rest.contains(['+', '*', '[']) {
        return None;
    }
    (!out.is_empty()).then_some(out)
}

fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

pub(super) fn top_statements(scanned: &outline::Code) -> Vec<usize> {
    (0..scanned.len())
        .filter(|at| {
            !scanned.carried(*at)
                && !scanned.at(*at).trim().is_empty()
                && scanned.at(*at).len() == scanned.at(*at).trim_start().len()
        })
        .collect()
}

pub(super) fn imports(scanned: &outline::Code) -> Vec<usize> {
    let mut out = top_statements(scanned);
    let mut guard = false;
    for at in 0..scanned.len() {
        let code = scanned.at(at).trim_start();
        if scanned.carried(at) || code.trim().is_empty() {
            continue;
        }
        let depth = scanned.at(at).len() - code.len();
        if depth == 0 {
            guard = TYPING.iter().any(|head| code.starts_with(head));
            continue;
        }
        if guard && (code.starts_with("import ") || code.starts_with("from ")) {
            out.push(at);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub(super) fn fold(scanned: &outline::Code, at: usize) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let mut line = at;
    loop {
        parts.push(scanned.at(line).trim());
        let next = line + 1;
        if !scanned.carried(next) {
            break;
        }
        line = next;
    }
    parts.join(" ")
}

fn defined(folded: &str) -> Option<(String, &'static str)> {
    let folded = folded.trim();
    let (rest, kind) = folded
        .strip_prefix("async def ")
        .map(|rest| (rest, "async def"))
        .or_else(|| folded.strip_prefix("def ").map(|rest| (rest, "def")))
        .or_else(|| folded.strip_prefix("class ").map(|rest| (rest, "class")))?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some((name, kind))
}

fn signature(folded: &str) -> String {
    folded
        .trim()
        .trim_end_matches(':')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn constant(folded: &str) -> Option<String> {
    let (left, right) = folded.split_once('=')?;
    if right.starts_with('=') {
        return None;
    }
    let name = left.split(':').next()?.trim();
    if name.is_empty() || name.contains([' ', '.']) {
        return None;
    }
    let mut letters = name.chars().filter(char::is_ascii_alphabetic);
    let first = letters.next()?;
    let caps = first.is_ascii_uppercase() && letters.all(|c| c.is_ascii_uppercase());
    caps.then(|| name.to_string())
}

fn forwarded(scanned: &outline::Code) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for at in top_statements(scanned) {
        let folded = fold(scanned, at);
        if !folded.starts_with("from ") {
            continue;
        }
        for name in imported(&folded) {
            if !name.starts_with('_') && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

fn imported(folded: &str) -> Vec<String> {
    let Some((_, tail)) = folded.split_once(" import ") else {
        return Vec::new();
    };
    let tail = tail.trim();
    let inner = tail
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(tail);
    let mut out = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let name = item
            .rsplit_once(" as ")
            .map_or(item, |(_, alias)| alias.trim());
        if name.is_empty() || name == "*" {
            continue;
        }
        out.push(name.to_string());
    }
    out
}
