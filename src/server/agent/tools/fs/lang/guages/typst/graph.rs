// Typst's facts for the graph: one file is one unit, the files it imports are what hangs under it, and its top-level `#let` names are what it offers.

use std::path::{Path, PathBuf};

use super::outline;
use crate::server::agent::tools::fs::lang::ModuleGraph;
use crate::server::agent::tools::fs::lang::graph::{Decl, Domain, Loader, RawEdge, Unit};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    view: None,
    admits: None,
};

// The one suffix this language sorts.
const SUFFIXES: &[&str] = &["typ"];

// Whether a path is one of this language's files, by suffix.
pub(super) fn sorts(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|suffix| SUFFIXES.iter().any(|s| s.eq_ignore_ascii_case(suffix)))
}

// The repository a file sits in: the nearest directory above holding `.git`, else the file's own folder.
pub(super) fn repo_root(dir: &Path, loader: &Loader) -> PathBuf {
    let dir = canonicalize_lenient(dir);
    dir.ancestors()
        .find(|at| loader.entry(&at.join(".git")).is_some())
        .map_or_else(|| dir.clone(), Path::to_path_buf)
}

// One file is one unit; its stem names it.
fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    if !loader.is_file(&path) || !sorts(&path) {
        return None;
    }
    Some(Unit {
        name: path.file_stem()?.to_string_lossy().into_owned(),
        place: path.clone(),
        entry: Some(path),
    })
}

// The trees a file is read against: its repository, and its own folder as the base its relative imports start from.
fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let start = if loader.is_dir(&path) {
        path
    } else {
        path.parent()?.to_path_buf()
    };
    let root = repo_root(&start, loader);
    Some(Domain { root, tree: start })
}

// The files this file imports directly, one declaration each.
fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let mut out: Vec<Decl> = Vec::new();
    for raw in edges(&unit.place, loader) {
        let Some(target) = raw.targets.first() else {
            continue;
        };
        let Some(child) = unit_of(target, loader) else {
            continue;
        };
        if child.place == unit.place || out.iter().any(|held| held.unit.place == child.place) {
            continue;
        }
        out.push(Decl {
            unit: child,
            line: Some(raw.line),
            from: Some(unit.place.clone()),
            tags: vec!["import".to_string()],
        });
    }
    out
}

// What a file offers an importer: the names its top-level `#let` binds, in declaration order.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let table = loader.table(path, &text);
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    for (index, line) in table.pieces() {
        if outline::shape(line) != Some("script") {
            continue;
        }
        let Some(text_line) = lines.get(index) else {
            continue;
        };
        let Some(name) = outline::let_name(text_line) else {
            continue;
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

// Every `#import` and `#include` this file writes outside its fences and comments, resolved to the file each lands on.
fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let mut out: Vec<RawEdge> = Vec::new();
    let mut fence: Option<usize> = None;
    for (at, line) in text.lines().enumerate() {
        if let Some(run) = fence {
            if outline::closes(line, run) {
                fence = None;
            }
            continue;
        }
        if let Some(run) = outline::opens(line) {
            fence = Some(run);
            continue;
        }
        let code = uncommented(line);
        let Some((wrote, symbols)) = directive(&code) else {
            continue;
        };
        let targets = lands(dir, &wrote, loader);
        out.push(RawEdge {
            line: at,
            wrote,
            symbols,
            targets,
            via: Vec::new(),
            re_export: false,
        });
    }
    out
}

// Where a written import path lands: relative to this file's folder, with `.typ` understood when the text leaves it off; a package or a URL lands nowhere here.
pub(super) fn lands(dir: &Path, wrote: &str, loader: &Loader) -> Vec<PathBuf> {
    if wrote.starts_with('@') || wrote.contains("://") {
        return Vec::new();
    }
    let named = Path::new(wrote);
    let full = if named.is_absolute() {
        named.to_path_buf()
    } else {
        dir.join(named)
    };
    let candidates = if full.extension().is_some() {
        vec![full]
    } else {
        vec![full.clone(), full.with_extension("typ")]
    };
    candidates
        .into_iter()
        .find(|one| loader.is_file(one))
        .map(|one| vec![canonicalize_lenient(&one)])
        .unwrap_or_default()
}

// The import or include one line writes: the path it names, and the names an import pulls.
fn directive(line: &str) -> Option<(String, Vec<String>)> {
    let (rest, importing) = if let Some(rest) = line.trim().strip_prefix("#import") {
        (rest, true)
    } else if let Some(rest) = line.trim().strip_prefix("#include") {
        (rest, false)
    } else {
        return None;
    };
    let quote = rest.find('"')?;
    let after = &rest[quote + 1..];
    let close = after.find('"')?;
    let wrote = after[..close].to_string();
    if wrote.is_empty() {
        return None;
    }
    let symbols = if importing {
        pull(&after[close + 1..])
    } else {
        Vec::new()
    };
    Some((wrote, symbols))
}

// The names an import pulls, from `: a, b` after its path; a `*` or a rename list yields none by name.
fn pull(tail: &str) -> Vec<String> {
    let Some(rest) = tail.trim_start().strip_prefix(':') else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for part in rest.split(',') {
        let word: String = part
            .trim()
            .chars()
            .take_while(|one| one.is_alphanumeric() || *one == '_' || *one == '-')
            .collect();
        if !word.is_empty() && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

// One line with a `//` comment removed, unless the `//` sits inside a string.
fn uncommented(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut string = false;
    while i < bytes.len() {
        let ch = line[i..].chars().next().expect("a char at the cursor");
        if ch == '"' {
            string = !string;
        } else if !string && ch == '/' && bytes.get(i + 1) == Some(&b'/') {
            return line[..i].to_string();
        }
        i += ch.len_utf8();
    }
    line.to_string()
}
