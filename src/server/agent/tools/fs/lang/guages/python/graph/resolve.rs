// Python import edge extraction and module path resolution.

use std::path::{Path, PathBuf};

use super::super::outline;
use super::hub::{all_names, domain, fold, imports, is_pkg, top_statements};
use crate::server::agent::tools::fs::lang::graph::{Domain, Loader, RawEdge};

// How many `__init__.py` files one forwarded name is followed through.
const HOPS: usize = 3;

// One file's imports: each name it brings in, resolved to the files it may land on.
pub(super) fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(dom) = domain(path, loader) else {
        return Vec::new();
    };
    let scanned = outline::strip(&text);
    let init = path.file_name().is_some_and(|name| name == "__init__.py");
    let listed = all_names(&text, &scanned).unwrap_or_default();
    let roots = search_roots(path, &dom, loader);
    let mut out = Vec::new();
    for at in imports(&scanned) {
        let folded = fold(&scanned, at);
        for entry in use_of(&folded) {
            let mut targets: Vec<PathBuf> = Vec::new();
            let mut via: Vec<PathBuf> = Vec::new();
            if entry.level == 0 {
                for root in &roots {
                    let found = resolve(
                        root,
                        &entry.module,
                        entry.symbol.as_deref(),
                        &dom.tree,
                        loader,
                        &mut via,
                    );
                    if !found.is_empty() {
                        targets = found;
                        break;
                    }
                }
            } else if let Ok(package) = package_of(path, &dom.tree)
                && let Some(base) = absolute(&package, entry.level, &entry.module)
            {
                targets = resolve(
                    &dom.tree,
                    &base,
                    entry.symbol.as_deref(),
                    &dom.tree,
                    loader,
                    &mut via,
                );
            }
            let shown = entry.bound.or(entry.symbol);
            let forwards = init || shown.as_ref().is_some_and(|name| listed.contains(name));
            out.push(RawEdge {
                line: at,
                wrote: entry.wrote,
                symbols: shown.into_iter().collect(),
                targets,
                via,
                re_export: forwards,
            });
        }
    }
    out
}

fn search_roots(path: &Path, dom: &Domain, loader: &Loader) -> Vec<PathBuf> {
    let inside = path
        .parent()
        .is_some_and(|dir| start_of_package(dir, loader).is_some());
    if inside {
        return vec![dom.tree.clone()];
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut dir = path.parent();
    while let Some(at) = dir {
        roots.push(at.to_path_buf());
        if at == dom.tree || !at.starts_with(&dom.tree) {
            break;
        }
        dir = at.parent();
    }
    if !roots.iter().any(|one| one == &dom.tree) {
        roots.push(dom.tree.clone());
    }
    roots
}

fn start_of_package(dir: &Path, loader: &Loader) -> Option<PathBuf> {
    let mut top = None;
    let mut at = Some(dir);
    while let Some(here) = at {
        if !is_pkg(here, loader) {
            break;
        }
        top = Some(here.to_path_buf());
        at = here.parent();
    }
    top
}

fn resolve(
    root: &Path,
    base: &[String],
    symbol: Option<&str>,
    tree: &Path,
    loader: &Loader,
    via: &mut Vec<PathBuf>,
) -> Vec<PathBuf> {
    let mut targets = match symbol {
        Some(name) => {
            submodule(base, name, root, loader).unwrap_or_else(|| landing(base, root, loader))
        }
        None => landing(base, root, loader),
    };
    if let Some(symbol) = symbol {
        let mut reached: Vec<PathBuf> = Vec::new();
        for file in &targets {
            if let Some(land) = follow(tree, file, symbol, loader, via)
                && !reached.contains(&land)
            {
                reached.push(land);
            }
        }
        if !reached.is_empty() {
            targets = reached;
        }
    }
    targets
}

struct ImportEntry {
    level: usize,
    module: Vec<String>,
    symbol: Option<String>,
    bound: Option<String>,
    wrote: String,
}

fn use_of(folded: &str) -> Vec<ImportEntry> {
    let folded = folded.trim();
    if let Some(rest) = folded.strip_prefix("import ") {
        let mut out = Vec::new();
        for item in rest.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let (path, alias) = match item.rsplit_once(" as ") {
                Some((path, alias)) => (path.trim(), Some(alias.trim().to_string())),
                None => (item, None),
            };
            let segs: Vec<String> = path.split('.').map(str::to_string).collect();
            if segs.iter().any(String::is_empty) {
                continue;
            }
            let bound = alias.or_else(|| segs.first().cloned());
            out.push(ImportEntry {
                level: 0,
                module: segs,
                symbol: None,
                bound,
                wrote: path.to_string(),
            });
        }
        return out;
    }
    let Some(rest) = folded.strip_prefix("from ") else {
        return Vec::new();
    };
    let Some((head, tail)) = rest.split_once(" import ") else {
        return Vec::new();
    };
    let head = head.trim();
    let level = head.chars().take_while(|c| *c == '.').count();
    let module: Vec<String> = head
        .trim_start_matches('.')
        .split('.')
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    let inner = tail.trim();
    let inner = inner
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(inner);
    let mut out = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() || item == "*" {
            continue;
        }
        let (orig, bound) = match item.rsplit_once(" as ") {
            Some((orig, alias)) => (orig.trim(), alias.trim()),
            None => (item, item),
        };
        if orig.is_empty() || orig == "*" || bound.is_empty() {
            continue;
        }
        out.push(ImportEntry {
            level,
            module: module.clone(),
            symbol: Some(orig.to_string()),
            bound: Some(bound.to_string()),
            wrote: head.to_string(),
        });
    }
    out
}

fn package_of(path: &Path, tree: &Path) -> std::result::Result<Vec<String>, ()> {
    let rel = path.strip_prefix(tree).map_err(|_| ())?;
    Ok(rel
        .parent()
        .map(|dir| {
            dir.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default())
}

fn absolute(package: &[String], level: usize, module: &[String]) -> Option<Vec<String>> {
    if level == 0 {
        return Some(module.to_vec());
    }
    let up = level - 1;
    if up > package.len() {
        return None;
    }
    let mut base = package[..package.len() - up].to_vec();
    base.extend(module.iter().cloned());
    Some(base)
}

fn landing(base: &[String], tree: &Path, loader: &Loader) -> Vec<PathBuf> {
    let at = base
        .iter()
        .fold(tree.to_path_buf(), |dir, part| dir.join(part));
    let mut out = Vec::new();
    for file in [at.with_extension("py"), at.with_extension("pyi")] {
        if loader.is_file(&file) {
            out.push(file);
        }
    }
    let entry = at.join("__init__.py");
    if loader.is_file(&entry) {
        out.push(entry);
    }
    out
}

fn submodule(base: &[String], name: &str, tree: &Path, loader: &Loader) -> Option<Vec<PathBuf>> {
    let mut segs = base.to_vec();
    segs.push(name.to_string());
    let found = landing(&segs, tree, loader);
    (!found.is_empty()).then_some(found)
}

fn follow(
    tree: &Path,
    file: &Path,
    symbol: &str,
    loader: &Loader,
    via: &mut Vec<PathBuf>,
) -> Option<PathBuf> {
    if !file.file_name().is_some_and(|name| name == "__init__.py") || via.len() >= HOPS {
        return Some(file.to_path_buf());
    }
    let Ok(package) = package_of(file, tree) else {
        return Some(file.to_path_buf());
    };
    let text = loader.read(file)?;
    let scanned = outline::strip(&text);
    for at in top_statements(&scanned) {
        let folded = fold(&scanned, at);
        if !folded.starts_with("from ") {
            continue;
        }
        for entry in use_of(&folded) {
            if entry.bound.as_deref() != Some(symbol) {
                continue;
            }
            let orig = entry.symbol.as_deref().unwrap_or(symbol);
            let Some(base) = absolute(&package, entry.level, &entry.module) else {
                continue;
            };
            let targets = submodule(&base, orig, tree, loader)
                .unwrap_or_else(|| landing(&base, tree, loader));
            let Some(land) = targets.into_iter().find(|path| path != file) else {
                continue;
            };
            via.push(file.to_path_buf());
            return follow(tree, &land, orig, loader, via);
        }
    }
    Some(file.to_path_buf())
}
