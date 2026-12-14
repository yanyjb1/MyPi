// The builder: language facts turned into one unit's neighbourhood. No language is named here.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::importers;
use super::view;
use super::{Around, Boundary, Child, Decl, Edge, Loader, RawEdge, Scope, Size, Subject, Unit};
use crate::server::agent::tools::fs::lang::ModuleGraph;

// The unit a file belongs to, without building anything else near it.
pub(crate) fn unit(graph: &ModuleGraph, loader: &Loader, file: &Path) -> Option<Unit> {
    (graph.unit_of?)(file, loader)
}

// One file's unit when the language does not say better.
fn file_unit(file: &Path) -> Unit {
    Unit {
        name: file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        place: file.to_path_buf(),
        entry: Some(file.to_path_buf()),
    }
}

fn resolve_unit(graph: &ModuleGraph, loader: &Loader, file: &Path) -> Unit {
    match graph.unit_of {
        Some(unit_of) => unit_of(file, loader).unwrap_or_else(|| file_unit(file)),
        None => file_unit(file),
    }
}

// The files whose text speaks for a unit: its entry, its file, or every file under its directory.
pub(crate) fn unit_texts(unit: &Unit, loader: &Loader) -> Vec<(PathBuf, Arc<String>)> {
    if let Some(entry) = &unit.entry {
        return loader
            .read(entry)
            .map(|text| vec![(entry.clone(), text)])
            .unwrap_or_default();
    }
    if loader.is_file(&unit.place) {
        return loader
            .read(&unit.place)
            .map(|text| vec![(unit.place.clone(), text)])
            .unwrap_or_default();
    }
    loader
        .entries(&unit.place)
        .iter()
        .filter(|entry| !entry.dir)
        .filter_map(|entry| {
            let text = loader.read(&entry.path)?;
            Some((entry.path.clone(), text))
        })
        .collect()
}

fn unit_interface(graph: &ModuleGraph, unit: &Unit, loader: &Loader) -> Vec<String> {
    let Some(interface) = graph.interface else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for (path, _text) in unit_texts(unit, loader) {
        for item in interface(&path, loader) {
            if !out.contains(&item) {
                out.push(item);
            }
        }
    }
    out
}

fn size_of(unit: &Unit, loader: &Loader) -> Size {
    if loader.is_dir(&unit.place) {
        let files = loader
            .entries(&unit.place)
            .iter()
            .filter(|entry| !entry.dir)
            .count();
        return Size::Files(files);
    }
    loader
        .read(&unit.place)
        .map_or(Size::Unknown, |text| Size::Lines(text.lines().count()))
}

fn has_children(graph: &ModuleGraph, unit: &Unit, loader: &Loader) -> bool {
    match graph.territory {
        Some(territory) => !territory(unit, loader).is_empty(),
        None => false,
    }
}

// Resolve one raw edge to the unit and the file it lands on.
fn land(graph: &ModuleGraph, loader: &Loader, raw: &RawEdge) -> Option<(Unit, PathBuf)> {
    let file = raw.targets.iter().find(|path| loader.is_file(path))?;
    Some((resolve_unit(graph, loader, file), file.clone()))
}

fn same_target(a: &Edge, b: &Edge) -> bool {
    match (&a.to_file, &b.to_file) {
        (Some(one), Some(other)) => one == other,
        (None, None) => a.wrote == b.wrote,
        _ => false,
    }
}

// Append an edge, merging symbols into an earlier one with the same target.
fn merge(out: &mut Vec<Edge>, edge: Edge) {
    if let Some(old) = out.iter_mut().find(|one| same_target(one, &edge)) {
        for symbol in edge.symbols {
            if !old.symbols.contains(&symbol) {
                old.symbols.push(symbol);
            }
        }
        if old.via.is_empty() {
            old.via = edge.via;
        }
        return;
    }
    out.push(edge);
}

fn edges_of(graph: &ModuleGraph, unit: &Unit, loader: &Loader) -> Vec<Edge> {
    let mut out: Vec<Edge> = Vec::new();
    for (file, _text) in unit_texts(unit, loader) {
        for raw in (graph.edges)(&file, loader) {
            let landed = land(graph, loader, &raw);
            merge(
                &mut out,
                Edge {
                    at: file.clone(),
                    to: landed.as_ref().map(|(unit, _)| unit.clone()),
                    to_file: landed.map(|(_, file)| file),
                    wrote: raw.wrote,
                    line: raw.line,
                    symbols: raw.symbols,
                    re_export: raw.re_export,
                    via: raw.via,
                },
            );
        }
    }
    out
}

fn children(graph: &ModuleGraph, loader: &Loader, unit: &Unit) -> Vec<Child> {
    let decls = match graph.territory {
        Some(territory) => territory(unit, loader),
        None => loader
            .entries(&unit.place)
            .iter()
            .filter(|entry| entry.dir)
            .map(|entry| Decl {
                unit: Unit {
                    name: entry.name.clone(),
                    place: entry.path.clone(),
                    entry: None,
                },
                line: None,
                from: None,
                tags: Vec::new(),
            })
            .collect(),
    };
    let mut out = Vec::new();
    for decl in decls {
        let interface = unit_interface(graph, &decl.unit, loader);
        // The child's own text is not a reference to itself.
        let own = decl
            .unit
            .entry
            .clone()
            .unwrap_or_else(|| decl.unit.place.clone());
        let outgoing = edges_of(graph, &decl.unit, loader)
            .into_iter()
            .filter(|edge| {
                edge.to_file
                    .as_ref()
                    .is_some_and(|file| file != &own && view::within(&unit.place, file))
            })
            .collect();
        out.push(Child {
            size: size_of(&decl.unit, loader),
            has_children: has_children(graph, &decl.unit, loader),
            tags: decl.tags,
            interface,
            outgoing,
            unit: decl.unit,
        });
    }
    out
}

fn declared_by(graph: &ModuleGraph, loader: &Loader, unit: &Unit) -> Option<Decl> {
    let territory = graph.territory?;
    let parent = graph.unit_of?(unit.place.parent()?, loader)?;
    territory(&parent, loader)
        .into_iter()
        .find(|decl| decl.unit.entry == unit.entry || decl.unit.place == unit.place)
}

// Keep the raw edges that point at the unit or into it, normalized to the unit itself.
fn incoming(
    graph: &ModuleGraph,
    loader: &Loader,
    unit: &Unit,
    scope: &Scope,
    found: Vec<(PathBuf, Vec<RawEdge>)>,
) -> Vec<Edge> {
    let mut out: Vec<Edge> = Vec::new();
    for (at, raws) in found {
        for raw in raws {
            if raw.re_export {
                continue;
            }
            let Some((to, _file)) = land(graph, loader, &raw) else {
                continue;
            };
            if !view::within(&unit.place, &to.place) {
                continue;
            }
            let keep = match scope {
                Scope::Whole => true,
                Scope::Parts(names) => {
                    !names.is_empty() && graph.admits.is_some_and(|admits| admits(&raw, names))
                }
            };
            if !keep {
                continue;
            }
            if let Some(old) = out.iter_mut().find(|edge| edge.at == at) {
                for symbol in raw.symbols {
                    if !old.symbols.contains(&symbol) {
                        old.symbols.push(symbol);
                    }
                }
                if !raw.via.is_empty() {
                    old.via = raw.via;
                }
                continue;
            }
            out.push(Edge {
                at: at.clone(),
                to: Some(unit.clone()),
                to_file: None,
                wrote: raw.wrote,
                line: raw.line,
                symbols: raw.symbols,
                re_export: false,
                via: raw.via,
            });
        }
    }
    out
}

// Build one unit's neighbourhood from a language's facts.
pub(crate) fn build(graph: &ModuleGraph, loader: &Loader, subject: &Subject<'_>) -> Around {
    let file = subject.file;
    // The subject's own text speaks for the unit; only the walk beyond it reads the disk.
    let self_loader = loader.pin(file, subject.text.clone());
    let unit = resolve_unit(graph, &self_loader, file);
    let domain = graph.domain.and_then(|domain| domain(file, &self_loader));
    let base = domain
        .as_ref()
        .map_or_else(|| unit.place.clone(), |domain| domain.root.clone());
    let outgoing = edges_of(graph, &unit, &self_loader);
    let (incoming, boundary) = match &domain {
        Some(domain) => {
            let (found, mut boundary) = importers::scan(graph, loader, &unit, domain);
            boundary.no_above = match (graph.unit_of, unit.place.parent()) {
                (Some(unit_of), Some(parent)) => unit_of(parent, loader).is_none(),
                _ => false,
            };
            (
                incoming(graph, loader, &unit, &subject.scope, found),
                boundary,
            )
        }
        None => (
            Vec::new(),
            Boundary {
                levels: 0,
                files: 0,
                stop: None,
                complete: false,
                no_above: true,
            },
        ),
    };
    Around {
        interface: unit_interface(graph, &unit, &self_loader),
        children: children(graph, &self_loader, &unit),
        declared_by: declared_by(graph, &self_loader, &unit),
        outgoing,
        incoming,
        boundary,
        base,
        file: file.to_path_buf(),
        unit,
    }
}
