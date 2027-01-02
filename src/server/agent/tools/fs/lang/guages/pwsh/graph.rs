// The PowerShell facts for the graph: one folder of scripts is one unit, its definitions are what it exposes, and a dot-source or a module import is an edge.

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
    view: None,
    admits: None,
};

// Whether this path is one of this language's files, by the suffix its name ends in.
pub(super) fn sorts(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|suffix| SUFFIXES.iter().any(|s| s.eq_ignore_ascii_case(suffix)))
}

// The nearest directory above a path that holds a repository, else the path's own folder.
fn project_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let start = if loader.is_dir(path) {
        path
    } else {
        path.parent()?
    };
    start
        .ancestors()
        .find(|dir| loader.entry(&dir.join(".git")).is_some())
        .map(Path::to_path_buf)
        .or_else(|| Some(start.to_path_buf()))
}

// The search domain: the repository both ways. A script is reached by the path a dot-source or an import spells out, from wherever it sits.
fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    Some(Domain {
        tree: root.clone(),
        root,
    })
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

// The folders a directory declares: every subfolder holding a PowerShell file outright. The language declares no child anywhere, so one points at no line.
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

// What one script exposes: every function, class and enum it defines, as its own header reads.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let parsed = loader.table(path, &text);
    let mut out: Vec<String> = Vec::new();
    for (_, line) in parsed.pieces() {
        if outline::shape(line).is_none() {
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

// One script's dot-source, `Import-Module` and `using module` lines, each resolved to the file it reads.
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
        let Some(wrote) = imported(raw) else {
            continue;
        };
        // A path the script computes at run time lands nowhere a reader can follow, unless it is the script's own folder.
        let expanded = replace_ci(&wrote, "$PSScriptRoot", &dir.to_string_lossy());
        if expanded.contains(['$', '`', '*']) {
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
        let targets = resolve(dir, &root, &expanded, loader);
        out.push(RawEdge {
            line: at,
            symbols: leaf_of(&wrote),
            wrote,
            targets,
            via: Vec::new(),
            re_export: false,
        });
    }
    out
}

// The path one line imports, when it imports one: `. ./a.ps1`, `Import-Module b.psm1`, `using module c.psm1`, with the quotes a shell allows around either.
fn imported(line: &str) -> Option<String> {
    let text = line.trim_start();
    let rest = if let Some(rest) = after_word(text, ".") {
        rest
    } else if let Some(rest) = after_word(text, "Import-Module") {
        rest
    } else if let Some(rest) = strip_prefix_ci(text, "using") {
        let rest = rest.trim_start();
        after_word(rest, "module")?
    } else {
        return None;
    };
    let rest = rest.trim_start();
    let rest = skip_parameters(rest);
    let token: String = match rest.chars().next() {
        Some(quote @ ('\'' | '"')) => rest[1..].chars().take_while(|c| *c != quote).collect(),
        _ => rest
            .chars()
            .take_while(|c| !c.is_whitespace() && !";|&<>(),".contains(*c))
            .collect(),
    };
    let token = token.trim();
    (!token.is_empty() && token != "#").then(|| token.to_string())
}

// The text after a whole word at the head of a line.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = strip_prefix_ci(text, word)?;
    rest.starts_with([' ', '\t']).then_some(rest)
}

// `text` without one case-insensitive `word` at its head.
fn strip_prefix_ci<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len())?;
    head.eq_ignore_ascii_case(word).then(|| &text[word.len()..])
}

// The text past any named module parameter an import carries before the module's own name, so `-Name Foo` and `-Name:Foo` both leave `Foo`.
fn skip_parameters(mut rest: &str) -> &str {
    loop {
        let trimmed = rest.trim_start();
        let Some(tail) = strip_prefix_ci(trimmed, "-name") else {
            return trimmed;
        };
        rest = tail.trim_start().trim_start_matches(':');
    }
}

// The file a token resolves to, when it lands inside the repository: a relative path from the script's folder, or a module name in the folder or beside it.
fn resolve(dir: &Path, root: &Path, token: &str, loader: &Loader) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let named = Path::new(token);
    if named.is_absolute() || token.contains('/') || token.contains('\\') {
        let file = if named.is_absolute() {
            named.to_path_buf()
        } else {
            dir.join(named)
        };
        let file = canonicalize_lenient(&file);
        if file.starts_with(root) && loader.is_file(&file) {
            out.push(file);
        }
        return out;
    }
    // A bare module name is looked up as a script, a manifest, or a module folder's own body, here and beside it.
    for base in [dir, root] {
        for candidate in [
            base.join(format!("{token}.psm1")),
            base.join(format!("{token}.psd1")),
            base.join(token).join(format!("{token}.psm1")),
        ] {
            let file = canonicalize_lenient(&candidate);
            if file.starts_with(root) && loader.is_file(&file) && !out.contains(&file) {
                out.push(file);
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

// Replace every ASCII case-insensitive occurrence of `needle` with `replacement`.
fn replace_ci(text: &str, needle: &str, replacement: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let target = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0usize;
    while let Some(pos) = lower[at..].find(&target) {
        let hit = at + pos;
        out.push_str(&text[at..hit]);
        out.push_str(replacement);
        at = hit + target.len();
    }
    out.push_str(&text[at..]);
    out
}

// The name an imported file is called by where it is written: its own file name.
fn leaf_of(wrote: &str) -> Vec<String> {
    Path::new(wrote)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .into_iter()
        .collect()
}
