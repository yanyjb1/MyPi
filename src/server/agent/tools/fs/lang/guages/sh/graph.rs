// The shell's facts for the graph: one folder of scripts is one unit, its functions are what it exposes, and a `source` is an edge.

use std::path::{Path, PathBuf};

use super::outline::{self, SUFFIXES};
use crate::server::agent::tools::fs::lang::ModuleGraph;
use crate::server::agent::tools::fs::lang::graph::{Decl, Domain, Loader, RawEdge, Unit};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    loose: Some(loose),
    view: None,
};

// Whether this path is one of this language's files, by the suffix its name ends in.
pub(super) fn sorts(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|suffix| SUFFIXES.contains(&suffix))
}

// The nearest directory above a path that holds a repository, else the path's own folder.
fn project_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let start = if loader.is_dir(path) {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    start
        .ancestors()
        .find(|dir| loader.entry(&dir.join(".git")).is_some())
        .map(Path::to_path_buf)
        .or_else(|| Some(start))
}

// The search domain: the repository both ways. A script is reached by the path a `source` spells out, from wherever it sits.
fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    Some(Domain {
        tree: root.clone(),
        root,
    })
}

// The tree a directory owns on its own, when no marker stands in it: a directory holding shell files outright.
fn loose(dir: &Path, loader: &Loader) -> Option<PathBuf> {
    let holds = loader
        .entries(dir)
        .iter()
        .any(|entry| !entry.dir && sorts(&entry.path));
    holds.then(|| dir.to_path_buf())
}

// Where a path belongs: one folder is one unit, its scripts sharing it. A directory answers too, so a parent can be found.
fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    let place = if loader.is_dir(&path) {
        path.clone()
    } else {
        if !sorts(&path) {
            return None;
        }
        path.parent()?.to_path_buf()
    };
    Some(Unit {
        name: name_of(&place, &root),
        // The folder's own text is every script it holds, so a unit names its directory and leaves the entry empty.
        place,
        entry: None,
    })
}

// The name a folder is known by: its path from the project root, or its own name when it is that root.
fn name_of(place: &Path, root: &Path) -> String {
    let rel = place.strip_prefix(root).unwrap_or(place);
    let parts: Vec<String> = rel
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .filter(|part| !part.is_empty() && part != ".")
        .collect();
    if parts.is_empty() {
        return place
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".to_string());
    }
    parts.join("/")
}

// The folders a directory declares: every subfolder holding a shell script outright. The shell declares no child anywhere, so one points at no line.
fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let mut out: Vec<Decl> = Vec::new();
    for entry in loader.entries(&unit.place).iter() {
        if !entry.dir {
            continue;
        }
        let Some(child) = unit_of(&entry.path, loader) else {
            continue;
        };
        if !loader
            .entries(&entry.path)
            .iter()
            .any(|file| !file.dir && sorts(&file.path))
        {
            continue;
        }
        out.push(Decl {
            unit: child,
            line: None,
            from: None,
            tags: vec!["dir".to_string()],
        });
    }
    out
}

// What one script exposes: every function it defines, as its own header reads.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let parsed = loader.table(path, &text);
    let mut out: Vec<String> = Vec::new();
    for (_, line) in parsed.pieces() {
        if outline::shape(line) != Some("fn") {
            continue;
        }
        let Some(exact) = line.exact.as_deref() else {
            continue;
        };
        let header = exact.split_whitespace().collect::<Vec<_>>().join(" ");
        if !header.is_empty() && !out.contains(&header) {
            out.push(header);
        }
    }
    out
}

// One script's `source` and `.` lines, each resolved to the file it reads.
fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(root) = project_root(path, loader) else {
        return Vec::new();
    };
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let mut out: Vec<RawEdge> = Vec::new();
    for (at, raw) in text.lines().enumerate() {
        let Some(wrote) = sourced(raw) else {
            continue;
        };
        // A path the script computes at run time lands nowhere a reader can follow.
        if wrote.contains(['$', '`', '*']) {
            out.push(RawEdge {
                symbols: leaf_of(&wrote),
                line: at,
                wrote,
                targets: Vec::new(),
                via: Vec::new(),
                re_export: false,
            });
            continue;
        }
        let named = Path::new(&wrote);
        let file = if named.is_absolute() {
            named.to_path_buf()
        } else {
            dir.join(named)
        };
        let file = canonicalize_lenient(&file);
        let inside = file.starts_with(&root) && loader.is_file(&file);
        out.push(RawEdge {
            line: at,
            symbols: leaf_of(&wrote),
            wrote,
            targets: inside.then_some(file).into_iter().collect(),
            via: Vec::new(),
            re_export: false,
        });
    }
    out
}

// The path one line sources, when it sources one: `source a.sh`, `. ./b.sh`, with the quotes a shell allows around either.
fn sourced(line: &str) -> Option<String> {
    let text = line.trim_start();
    let rest = match text.strip_prefix("source") {
        Some(rest) if rest.starts_with([' ', '\t']) => rest,
        _ => match text.strip_prefix('.') {
            Some(rest) if rest.starts_with([' ', '\t']) => rest,
            _ => return None,
        },
    };
    let rest = rest.trim_start();
    let token: String = match rest.chars().next() {
        Some(quote @ ('\'' | '"')) => rest[1..].chars().take_while(|c| *c != quote).collect(),
        _ => rest
            .chars()
            .take_while(|c| !c.is_whitespace() && !";|&<>".contains(*c))
            .collect(),
    };
    let token = token.trim();
    (!token.is_empty() && token != "#").then(|| token.to_string())
}

// The name a sourced file is called by where it is written: its own file name.
fn leaf_of(wrote: &str) -> Vec<String> {
    Path::new(wrote)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .into_iter()
        .collect()
}
