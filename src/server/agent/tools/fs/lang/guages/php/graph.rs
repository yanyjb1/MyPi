// PHP's facts for the module graph: PSR-4 `use` statements and literal `require`/`include` paths form its edges.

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
        .is_some_and(|ext| ext.eq_ignore_ascii_case("php"))
}

fn project_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let start = if loader.is_dir(path) {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    if let Some(root) = start
        .ancestors()
        .find(|dir| loader.is_file(&dir.join("composer.json")))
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
        let Some(kind) = outline::shape(line) else {
            continue;
        };
        let Some(exact) = line.exact.as_deref() else {
            continue;
        };
        let trimmed = exact.trim();
        let exposed = matches!(kind, "class" | "interface" | "trait" | "enum")
            || trimmed.starts_with("public ")
            || trimmed.starts_with("function ")
            || trimmed.starts_with("const ");
        if exposed && !out.iter().any(|s| s == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(root) = project_root(path, loader) else {
        return Vec::new();
    };
    let dir = path.parent().unwrap_or(path);
    let psr4 = psr4_map(&root, loader);
    let stripped = outline::strip(&text);
    let raw_lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();

    for (line_idx, clean) in stripped.lines().enumerate() {
        let trimmed = clean.trim();
        if let Some(rest) = trimmed.strip_prefix("use ") {
            // Skip `use function`/`use const` and closure `use ($x)`.
            let rest = rest.trim_start();
            if rest.starts_with('(') {
                continue;
            }
            let rest = rest
                .strip_prefix("function ")
                .or_else(|| rest.strip_prefix("const "))
                .unwrap_or(rest);
            let fqn = rest
                .split([';', ','])
                .next()
                .unwrap_or("")
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_start_matches('\\');
            if !fqn.is_empty() && !fqn.contains('{') {
                let targets = resolve_psr4(&root, &psr4, fqn, loader)
                    .into_iter()
                    .collect();
                let leaf = fqn
                    .rsplit('\\')
                    .next()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .into_iter()
                    .collect();
                out.push(RawEdge {
                    line: line_idx,
                    symbols: leaf,
                    wrote: fqn.to_string(),
                    targets,
                    via: Vec::new(),
                    re_export: false,
                });
            }
            continue;
        }

        if let Some(req) = extract_require(raw_lines.get(line_idx).copied().unwrap_or("")) {
            let candidate = canonicalize_lenient(&dir.join(&req));
            let targets = if loader.is_file(&candidate) {
                vec![candidate]
            } else {
                Vec::new()
            };
            let leaf = Path::new(&req)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .into_iter()
                .collect();
            out.push(RawEdge {
                line: line_idx,
                symbols: leaf,
                wrote: req,
                targets,
                via: Vec::new(),
                re_export: false,
            });
        }
    }
    out
}

fn psr4_map(root: &Path, loader: &Loader) -> Vec<(String, String)> {
    let Some(text) = loader.read(&root.join("composer.json")) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for section in ["autoload", "autoload-dev"] {
        let Some(map) = val
            .get(section)
            .and_then(|s| s.get("psr-4"))
            .and_then(|p| p.as_object())
        else {
            continue;
        };
        for (ns, dir) in map {
            if let Some(dir_str) = dir.as_str() {
                out.push((ns.clone(), dir_str.to_string()));
            } else if let Some(arr) = dir.as_array() {
                for item in arr.iter().filter_map(|v| v.as_str()) {
                    out.push((ns.clone(), item.to_string()));
                }
            }
        }
    }
    // Longest namespace prefix first so more specific PSR-4 mappings win.
    out.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    out
}

fn resolve_psr4(
    root: &Path,
    psr4: &[(String, String)],
    fqn: &str,
    loader: &Loader,
) -> Option<PathBuf> {
    for (prefix, base) in psr4 {
        let Some(rest) = fqn.strip_prefix(prefix.as_str()) else {
            continue;
        };
        let rel = format!("{}.php", rest.replace('\\', "/"));
        let candidate = canonicalize_lenient(&root.join(base).join(rel));
        if loader.is_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn extract_require(raw: &str) -> Option<String> {
    let trimmed = raw.trim_start();
    let rest = ["require_once", "require", "include_once", "include"]
        .iter()
        .find_map(|kw| {
            let after = trimmed.strip_prefix(*kw)?;
            (after.starts_with(char::is_whitespace) || after.starts_with('('))
                .then_some(after.trim_start())
        })?;
    let rest = rest.trim_start_matches('(').trim_start();
    let rest = rest
        .strip_prefix("__DIR__")
        .map(|s| s.trim_start().trim_start_matches('.').trim_start())
        .unwrap_or(rest);
    let quote = rest.chars().next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let inner = &rest[1..];
    let end = inner.find(quote)?;
    let path = inner[..end].trim_start_matches('/');
    (!path.is_empty() && !path.contains('$')).then(|| path.to_string())
}
