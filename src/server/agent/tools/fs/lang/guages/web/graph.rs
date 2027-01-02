// The web's facts for the module graph: a page is the hub, and every stylesheet and script it names hangs off it.
// The web's narration of one neighbourhood: what this file offers, what hangs off it, and which files named it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::outline::{css, html, js};
use crate::server::agent::tools::fs::lang::graph::{
    Around, Child, Decl, Domain, Edge, Loader, RawEdge, Size, Unit, view,
};
use crate::server::agent::tools::fs::lang::{ModuleGraph, Row};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    view: Some(view),
    admits: None,
};

// The page a directory serves, in the order a server would try them.
const PAGES: &[&str] = &["index.html", "index.htm"];

// Names one interface line lists before the rest fold into a count.
const LISTED: usize = 12;

// Past this many importers, `up` folds them by directory.
const GROUP_AT: usize = 200;

// The page root this path is read against: the nearest directory above it that serves a page, its own directory otherwise.
pub(super) fn page_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let path = canonicalize_lenient(path);
    let start = if loader.is_dir(&path) {
        path
    } else {
        path.parent()?.to_path_buf()
    };
    Some(
        start
            .ancestors()
            .find(|dir| PAGES.iter().any(|one| loader.is_file(&dir.join(one))))
            .map(Path::to_path_buf)
            .unwrap_or(start),
    )
}

fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let page = page_root(path, loader)?;
    Some(Domain {
        root: page.clone(),
        tree: page,
    })
}

// Where a path belongs: a page is one unit named by its own directory when it is that directory's page, a stylesheet or a script one unit named by its file.
fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    if !loader.is_file(&path) {
        return None;
    }
    let dom = domain(&path, loader)?;
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let page = PAGES.iter().any(|name| path.ends_with(name));
    let name = if page {
        path.parent()
            .and_then(|dir| dir.strip_prefix(&dom.tree).ok())
            .map(|rel| rel.to_string_lossy().into_owned())
            .filter(|rel| !rel.is_empty())
            .unwrap_or_else(|| "index".to_string())
    } else {
        path.strip_prefix(&dom.tree)
            .map(|rel| rel.to_string_lossy().into_owned())
            .unwrap_or_else(|_| stem.clone())
    };
    Some(Unit {
        name,
        place: path.clone(),
        entry: Some(path),
    })
}

// What one unit holds: the files its own text names and that exist on disk.
fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let mut out: Vec<Decl> = Vec::new();
    for raw in edges(&unit.place, loader) {
        let Some(target) = raw.targets.first() else {
            continue;
        };
        let Some(child) = unit_of(target, loader) else {
            continue;
        };
        if out.iter().any(|held| held.unit.place == child.place) {
            continue;
        }
        out.push(Decl {
            unit: child,
            line: Some(raw.line),
            from: Some(unit.place.clone()),
            tags: vec!["asset".to_string()],
        });
    }
    out
}

// What one file offers the rest of the page: a page's ids, a stylesheet's selectors, a script's exports.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    match super::outline::kind(path) {
        Some("html") => {
            let tags = html::scan(&text);
            for (kind, name, _) in html::anchors(&tags) {
                if kind == '#' && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        Some("css") => {
            let table = loader.table(path, &text);
            for (_, name, _) in css::anchors(&table) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        Some("js") => out = js::exports(&js::strip(&text), &text),
        _ => {}
    }
    if out.len() > LISTED {
        let more = out.len() - LISTED;
        out.truncate(LISTED);
        out.push(format!("[+{more} more]"));
    }
    out
}

// Every file this text names, with the line it stands on and where it lands.
fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(dom) = domain(path, loader) else {
        return Vec::new();
    };
    let mut out: Vec<RawEdge> = Vec::new();
    match super::outline::kind(path) {
        Some("html") => {
            let tags = html::scan(&text);
            for (line, href) in html::refs(&tags) {
                out.push(RawEdge {
                    line,
                    wrote: href.clone(),
                    symbols: Vec::new(),
                    targets: land(path, &dom.tree, &href, loader),
                    via: Vec::new(),
                    re_export: false,
                });
            }
        }
        Some("css") => {
            for (line, href) in css::imports(&css::strip(&text), &text) {
                out.push(RawEdge {
                    line,
                    wrote: href.clone(),
                    symbols: Vec::new(),
                    targets: land(path, &dom.tree, &href, loader),
                    via: Vec::new(),
                    re_export: false,
                });
            }
        }
        Some("js") => {
            for (line, href, symbols) in js::refs(&js::strip(&text), &text) {
                out.push(RawEdge {
                    line,
                    wrote: href.clone(),
                    symbols,
                    targets: land(path, &dom.tree, &href, loader),
                    via: Vec::new(),
                    re_export: false,
                });
            }
        }
        _ => {}
    }
    out
}

// The files a reference lands on: a path opening with `/` is read from the page root, anything else from the referring file's own directory. A target that is not on disk lands nowhere, and the edge keeps only what it wrote.
fn land(path: &Path, root: &Path, wrote: &str, loader: &Loader) -> Vec<PathBuf> {
    if wrote.starts_with("http://") || wrote.starts_with("https://") || wrote.starts_with("//") {
        return Vec::new();
    }
    let cut = wrote.split(['?', '#']).next().unwrap_or(wrote);
    if cut.is_empty() {
        return Vec::new();
    }
    let joined = if let Some(rest) = cut.strip_prefix('/') {
        root.join(rest)
    } else {
        let Some(dir) = path.parent() else {
            return Vec::new();
        };
        dir.join(cut)
    };
    let found = canonicalize_lenient(&joined);
    loader
        .is_file(&found)
        .then_some(found)
        .into_iter()
        .collect()
}

pub(crate) fn view(around: &Around, loader: &Loader, batch: &BTreeSet<PathBuf>) -> Vec<Row> {
    let base = around.base.as_path();
    let place = format!(
        "{}{}",
        view::rel(base, &around.unit.place),
        if loader.is_dir(&around.unit.place) {
            "/"
        } else {
            ""
        }
    );
    let mut rows: Vec<Row> = vec![row(format!("--- {} {} ---", title(around, &place), place))];
    rows.push(row(format!(
        "interface ({}): {}",
        around.interface.len(),
        view::joined_all(&around.interface)
    )));
    if around.children.is_empty() {
        rows.push(row("down (0): none".to_string()));
    } else {
        rows.push(row(view::heading("down", around.children.len())));
        for child in &around.children {
            rows.push(row(child_line(base, child, batch)));
        }
    }
    section(base, "out", &around.outgoing, &mut rows);
    let mut up: Vec<String> = Vec::new();
    if around.incoming.len() > GROUP_AT {
        up.extend(view::grouped(base, &around.incoming));
    } else {
        for edge in &around.incoming {
            up.push(up_line(base, edge));
        }
    }
    if up.is_empty() {
        rows.push(row("up (0): none".to_string()));
    } else {
        rows.push(row(view::heading("up", up.len())));
        for line in up {
            rows.push(row(format!("  {line}")));
        }
    }
    rows.push(row(scan_line(around)));
    rows
}

fn row(text: String) -> Row {
    Row {
        heading: None,
        text: view::clip(text),
    }
}

// What this file is, in the page's own words. A unit named after its own place says it once.
fn title(around: &Around, place: &str) -> String {
    let kind = match around.unit.place.extension().and_then(|e| e.to_str()) {
        Some("html" | "htm") => "page",
        Some("css") => "stylesheet",
        Some("js" | "mjs" | "cjs") => "script",
        _ => "web",
    };
    if around.unit.name.is_empty() || around.unit.name == place {
        kind.to_string()
    } else {
        format!("{kind} {}", around.unit.name)
    }
}

fn section(base: &Path, label: &str, edges: &[Edge], rows: &mut Vec<Row>) {
    if edges.is_empty() {
        rows.push(row(format!("{label} (0): none")));
        return;
    }
    rows.push(row(view::heading(label, edges.len())));
    for edge in edges {
        rows.push(row(edge_line(base, edge)));
    }
}

// One out edge: the file it lands on, or the path it wrote when nothing is there.
fn edge_line(base: &Path, edge: &Edge) -> String {
    let mut line = match &edge.to_file {
        Some(file) => format!(
            "  {}:{} → {}",
            view::rel(base, &edge.at),
            edge.line + 1,
            view::rel(base, file)
        ),
        None => format!(
            "  {}:{} → {}  (missing)",
            view::rel(base, &edge.at),
            edge.line + 1,
            edge.wrote
        ),
    };
    if !edge.symbols.is_empty() {
        line.push_str(&format!("  {}", view::joined(&edge.symbols)));
    }
    view::clip(line)
}

// One child: its kind, its own surface, and whether this batch wrote it.
fn child_line(base: &Path, child: &Child, batch: &BTreeSet<PathBuf>) -> String {
    let size = match child.size {
        Size::Files(n) => view::plural(n, "file"),
        Size::Lines(n) => format!("{n}L"),
        Size::Unknown => "?".to_string(),
    };
    let mut line = format!(
        "  {} {} {} {}",
        view::rel(base, &child.unit.place),
        size,
        child.tags.join(" "),
        view::plural(child.interface.len(), "name")
    );
    if batch.contains(&child.unit.place) {
        line.push_str(" [body in this batch]");
    }
    view::clip(line)
}

// One importer, as the `up` section prints it.
fn up_line(base: &Path, edge: &Edge) -> String {
    let mut line = format!("{}:{}", view::rel(base, &edge.at), edge.line + 1);
    if !edge.symbols.is_empty() {
        line.push_str(&format!(" names {}", view::joined(&edge.symbols)));
    }
    view::clip(line)
}

// The walk's own account. A page's unit is its file, so its parent directory is never a unit and `no_above` says nothing here; only `complete` or a budget stop says how far the walk got.
fn scan_line(around: &Around) -> String {
    let boundary = &around.boundary;
    let up = if boundary.complete {
        "web root (complete)".to_string()
    } else {
        match &boundary.stop {
            Some(dir) => format!("{} (budget)", view::rel(&around.base, dir)),
            None => "stopped".to_string(),
        }
    };
    format!(
        "[scan: up→{up} | down→what this file names | {}, {} files]",
        view::plural(boundary.levels, "level"),
        boundary.files
    )
}
