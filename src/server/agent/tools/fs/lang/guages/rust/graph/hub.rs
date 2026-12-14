// Rust's module graph: crate units, territory declarations, exports, and resolved `use` edges.

use std::path::{Path, PathBuf};

use super::{syntax, view};

use crate::server::agent::tools::fs::lang::ModuleGraph;
use crate::server::agent::tools::fs::lang::graph::{Decl, Domain, Loader, RawEdge, Unit};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    view: Some(view::view),
    admits: None,
};

fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    let root = crate_root(&path, loader)?;
    let src = root.join("src");
    let rel = path.strip_prefix(&src).ok()?;
    if loader.is_dir(&path) {
        let chain = parts_of(rel);
        let entry = hub_of(&path, &src, loader);
        return Some(Unit {
            name: chain.join("::"),
            place: path,
            entry,
        });
    }
    let stem = rel.file_stem()?.to_string_lossy().into_owned();
    let parent = rel.parent().unwrap_or_else(|| Path::new(""));
    let mut chain = parts_of(parent);
    let mut dir = src.join(parent);
    let root_hub = chain.is_empty() && (stem == "lib" || stem == "main");
    if stem != "mod" && !root_hub {
        let child = dir.join(&stem);
        if loader.is_dir(&child) {
            chain.push(stem.clone());
            dir = child;
        }
    }
    let mut entry = hub_of(&dir, &src, loader);
    if entry.is_none()
        && loader
            .read(&path)
            .is_some_and(|text| syntax::declares_modules(&text))
    {
        entry = Some(path.clone());
    }
    Some(Unit {
        name: chain.join("::"),
        place: dir,
        entry,
    })
}

fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = crate_root(&path, loader)?;
    let tree = root.join("src");
    loader.is_dir(&tree).then_some(Domain { root, tree })
}

fn child_base(unit: &Unit, loader: &Loader) -> PathBuf {
    if loader.is_dir(&unit.place) {
        return unit.place.clone();
    }
    let Some(stem) = unit.place.file_stem() else {
        return unit.place.clone();
    };
    let beside = unit.place.with_file_name(stem);
    if loader.is_dir(&beside) {
        beside
    } else {
        unit.place.clone()
    }
}

fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let text = unit
        .entry
        .as_ref()
        .and_then(|entry| loader.read(entry))
        .unwrap_or_default();
    let base = child_base(unit, loader);
    let mut out = Vec::new();
    let mut declared = false;
    for (line, (name, vis)) in syntax::declarations(&text) {
        declared = true;
        let Some((path, dir)) = resolve_child(&base, &name, loader) else {
            continue;
        };
        out.push(Decl {
            unit: Unit {
                name: name.clone(),
                place: if dir { base.join(&name) } else { path.clone() },
                entry: Some(path),
            },
            line: Some(line),
            from: unit.entry.clone(),
            tags: vec![vis],
        });
    }
    if declared {
        return out;
    }
    for child in loader.entries(&base).iter() {
        if child.dir {
            continue;
        }
        let Some(stem) = child.name.strip_suffix(".rs") else {
            continue;
        };
        if stem == "mod" || Some(&child.path) == unit.entry.as_ref() {
            continue;
        }
        out.push(Decl {
            unit: Unit {
                name: stem.to_string(),
                place: child.path.clone(),
                entry: Some(child.path.clone()),
            },
            line: None,
            from: None,
            tags: vec!["?".to_string()],
        });
    }
    out
}

fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let mut out = syntax::export_items(path, &text);
    for item in syntax::re_exports(&text) {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(root) = crate_root(path, loader) else {
        return Vec::new();
    };
    let src = root.join("src");
    let Some(chain) = chain_of(path, &src) else {
        return Vec::new();
    };
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let mut table: Option<Vec<Forward>> = None;
    let mut out = Vec::new();
    for stmt in syntax::scan_uses(&text) {
        for (raw, _) in syntax::expand_named(&stmt.body) {
            let wrote = raw.join("::");
            let Some(full) = written(&raw, &chain, dir, loader) else {
                out.push(RawEdge {
                    line: stmt.line,
                    wrote,
                    symbols: raw.last().cloned().into_iter().collect(),
                    targets: Vec::new(),
                    via: Vec::new(),
                    re_export: stmt.public,
                });
                continue;
            };
            let (resolved, via) = if prefix_of(&full, &src, loader).is_some() {
                (full.clone(), Vec::new())
            } else {
                let table = table.get_or_insert_with(|| forwards(path, &src, loader));
                trace(&full, table)
            };
            let mut targets = Vec::new();
            let mut k = resolved.len();
            while k > 0 {
                if let Some(files) = module_files(&resolved[..k], &src, loader) {
                    targets = files;
                    break;
                }
                k -= 1;
            }
            out.push(RawEdge {
                line: stmt.line,
                wrote,
                symbols: resolved.last().cloned().into_iter().collect(),
                targets,
                via,
                re_export: stmt.public,
            });
        }
    }
    out
}

fn parts_of(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect()
}

fn crate_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| loader.is_file(&dir.join("Cargo.toml")))
        .map(Path::to_path_buf)
}

fn chain_of(file: &Path, src: &Path) -> Option<Vec<String>> {
    let rel = file.strip_prefix(src).ok()?;
    let stem = rel.file_stem()?.to_string_lossy().into_owned();
    let mut chain = rel.parent().map(parts_of).unwrap_or_default();
    if stem != "mod" && !(chain.is_empty() && (stem == "lib" || stem == "main")) {
        chain.push(stem);
    }
    Some(chain)
}

fn hub_of(dir: &Path, src: &Path, loader: &Loader) -> Option<PathBuf> {
    if dir == src {
        let lib = src.join("lib.rs");
        if loader.is_file(&lib) {
            return Some(lib);
        }
        let main = src.join("main.rs");
        return loader.is_file(&main).then_some(main);
    }
    let module = dir.join("mod.rs");
    if loader.is_file(&module) {
        return Some(module);
    }
    let sibling = dir.with_extension("rs");
    loader.is_file(&sibling).then_some(sibling)
}

fn resolve_child(dir: &Path, name: &str, loader: &Loader) -> Option<(PathBuf, bool)> {
    let place = dir.join(name);
    let module = place.join("mod.rs");
    if loader.is_file(&module) {
        return Some((module, true));
    }
    let file = dir.join(format!("{name}.rs"));
    if !loader.is_file(&file) {
        return None;
    }
    Some((file, loader.is_dir(&place)))
}

struct Forward {
    at: Vec<String>,
    to: Vec<String>,
    from: PathBuf,
}

fn forwards(path: &Path, src: &Path, loader: &Loader) -> Vec<Forward> {
    let mut out = Vec::new();
    let mut place = path.parent().map(Path::to_path_buf);
    while let Some(dir) = place {
        if !dir.starts_with(src) {
            break;
        }
        if let Some(hub) = hub_of(&dir, src, loader)
            && let Some(chain) = chain_of(&hub, src)
            && let Some(text) = loader.read(&hub)
        {
            for stmt in syntax::scan_uses(&text).into_iter().filter(|s| s.public) {
                for (path, name) in syntax::expand_named(&stmt.body) {
                    let Some(to) = written(&path, &chain, &dir, loader) else {
                        continue;
                    };
                    let mut at = chain.clone();
                    at.push(name);
                    out.push(Forward {
                        at,
                        to,
                        from: hub.clone(),
                    });
                }
            }
        }
        if dir == src {
            break;
        }
        place = dir.parent().map(Path::to_path_buf);
    }
    out
}

fn trace(path: &[String], forwards: &[Forward]) -> (Vec<String>, Vec<PathBuf>) {
    let mut current = path.to_vec();
    let mut via = Vec::new();
    for _ in 0..8 {
        let mut found: Option<&Forward> = None;
        for forward in forwards {
            if current.len() < forward.at.len() || current[..forward.at.len()] != forward.at[..] {
                continue;
            }
            if found.is_none_or(|old| old.at.len() < forward.at.len()) {
                found = Some(forward);
            }
        }
        let Some(forward) = found else {
            break;
        };
        let mut next = forward.to.clone();
        next.extend(current[forward.at.len()..].iter().cloned());
        if next == current {
            break;
        }
        current = next;
        via.push(forward.from.clone());
    }
    (current, via)
}

fn written(path: &[String], chain: &[String], dir: &Path, loader: &Loader) -> Option<Vec<String>> {
    if let Some(absolute) = absolute(path, chain) {
        return Some(absolute);
    }
    let first = path.first()?;
    let beside =
        loader.is_file(&dir.join(format!("{first}.rs"))) || loader.is_dir(&dir.join(first));
    beside.then(|| {
        let mut base = chain.to_vec();
        base.extend(path.iter().cloned());
        base
    })
}

fn absolute(path: &[String], chain: &[String]) -> Option<Vec<String>> {
    let (mut base, rest) = match path.first().map(String::as_str)? {
        "crate" => (Vec::new(), &path[1..]),
        "self" => (chain.to_vec(), &path[1..]),
        "super" => {
            let mut up = 0;
            while path.get(up).map(String::as_str) == Some("super") {
                up += 1;
            }
            if up > chain.len() {
                return None;
            }
            (chain[..chain.len() - up].to_vec(), &path[up..])
        }
        _ => return None,
    };
    base.extend(rest.iter().filter(|part| part.as_str() != "self").cloned());
    Some(base)
}

fn prefix_of(path: &[String], src: &Path, loader: &Loader) -> Option<Vec<String>> {
    let mut k = path.len();
    while k > 0 {
        if module_files(&path[..k], src, loader).is_some() {
            return Some(path[..k].to_vec());
        }
        k -= 1;
    }
    None
}

fn module_files(segs: &[String], src: &Path, loader: &Loader) -> Option<Vec<PathBuf>> {
    let base = segs
        .iter()
        .fold(src.to_path_buf(), |dir, part| dir.join(part));
    let mut out = Vec::new();
    let file = base.with_extension("rs");
    if loader.is_file(&file) {
        out.push(file);
    }
    let module = base.join("mod.rs");
    if loader.is_file(&module) {
        out.push(module);
    }
    (!out.is_empty()).then_some(out)
}
