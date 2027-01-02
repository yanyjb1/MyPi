// Zig's facts for the module graph: each `.zig` file is a module unit, and `@import("...")` forms its edges.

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

fn sorts(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext == "zig")
}

fn project_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let start = if loader.is_dir(path) {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    if let Some(root) = start
        .ancestors()
        .find(|dir| loader.is_file(&dir.join("build.zig")))
    {
        return Some(root.to_path_buf());
    }
    Some(start)
}

fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    Some(Domain {
        tree: root.clone(),
        root,
    })
}

fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    if loader.is_dir(&path) {
        let rel = path.strip_prefix(&root).ok()?;
        let name = rel
            .to_string_lossy()
            .replace('\\', "/")
            .trim_matches('/')
            .to_string();
        return Some(Unit {
            name: if name.is_empty() {
                root.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            } else {
                name
            },
            place: path,
            entry: None,
        });
    }
    if !sorts(&path) {
        return None;
    }
    let rel = path.strip_prefix(&root).ok()?;
    let name = rel
        .with_extension("")
        .to_string_lossy()
        .replace('\\', "/");
    Some(Unit {
        name,
        place: path.parent()?.to_path_buf(),
        entry: Some(path),
    })
}

fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let mut out = Vec::new();
    for entry in loader.entries(&unit.place).iter() {
        if entry.dir || !sorts(&entry.path) {
            continue;
        }
        if unit.entry.as_ref().is_some_and(|e| e == &entry.path) {
            continue;
        }
        let Some(child) = unit_of(&entry.path, loader) else {
            continue;
        };
        out.push(Decl {
            unit: child,
            line: Some(0),
            from: None,
            tags: vec!["module".to_string()],
        });
    }
    out
}

fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let table = loader.table(path, &text);
    let mut out = Vec::new();
    for (_, line) in table.pieces() {
        let Some(exact) = line.exact.as_deref() else {
            continue;
        };
        let trimmed = exact.trim();
        if !trimmed.starts_with("pub ") {
            continue;
        }
        let sig = trimmed.to_string();
        if !out.contains(&sig) {
            out.push(sig);
        }
    }
    out
}

fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let stripped = outline::strip(&text);
    let raw_lines: Vec<&str> = text.lines().collect();
    let dir = path.parent().unwrap_or(path);
    let mut out = Vec::new();

    for (line_idx, clean) in stripped.lines().enumerate() {
        if !clean.contains("@import") {
            continue;
        }
        let raw = raw_lines.get(line_idx).copied().unwrap_or("");
        for wrote in extract_imports(raw) {
            let targets = if wrote.ends_with(".zig") {
                let candidate = canonicalize_lenient(&dir.join(&wrote));
                if loader.is_file(&candidate) {
                    vec![candidate]
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            let leaf = wrote
                .trim_end_matches(".zig")
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .into_iter()
                .collect();
            out.push(RawEdge {
                line: line_idx,
                symbols: leaf,
                wrote,
                targets,
                via: Vec::new(),
                re_export: raw.trim_start().starts_with("pub "),
            });
        }
    }
    out
}

fn extract_imports(line: &str) -> Vec<String> {
    let code = line.split("//").next().unwrap_or(line);
    let mut out = Vec::new();
    let mut rest = code;
    while let Some(at) = rest.find("@import") {
        rest = &rest[at + "@import".len()..];
        let trimmed = rest.trim_start();
        let Some(after_lparen) = trimmed.strip_prefix('(') else {
            continue;
        };
        let after_lparen = after_lparen.trim_start();
        let Some(after_quote) = after_lparen.strip_prefix('"') else {
            continue;
        };
        let Some(end) = after_quote.find('"') else {
            break;
        };
        let target = after_quote[..end].trim();
        if !target.is_empty() {
            out.push(target.to_string());
        }
        rest = &after_quote[end + 1..];
    }
    out
}
