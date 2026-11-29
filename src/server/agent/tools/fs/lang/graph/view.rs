// The default narration and its printing parts: every view is assembled from these, so widths and counts never drift.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::{Around, Boundary, Edge, Loader, Size};
use crate::server::agent::tools::fs::lang::{ModuleGraph, Row};

// Fold this many importers by directory; below it, print them one by one.
const GROUP_AT: usize = 200;

// One neighbourhood as rows: the language's narration, or the machine's default.
pub(crate) fn render(
    graph: &ModuleGraph,
    around: &Around,
    loader: &Loader,
    batch: &BTreeSet<PathBuf>,
) -> Vec<Row> {
    match graph.view {
        Some(view) => view(around, loader, batch),
        None => default_view(around, loader, batch),
    }
}

pub(crate) fn default_view(
    around: &Around,
    _loader: &Loader,
    batch: &BTreeSet<PathBuf>,
) -> Vec<Row> {
    let base = &around.base;
    let mut rows: Vec<Row> = Vec::new();
    rows.push(Row {
        heading: Some(around.unit.name.clone()),
        text: format!("  {}", rel(base, around.unit.place.as_path())),
    });
    if !around.interface.is_empty() {
        rows.push(Row {
            heading: Some(heading("interface", around.interface.len())),
            text: String::new(),
        });
        for item in &around.interface {
            rows.push(Row {
                heading: None,
                text: item_line(item),
            });
        }
    }
    if !around.children.is_empty() {
        rows.push(Row {
            heading: Some(heading("children", around.children.len())),
            text: String::new(),
        });
        for child in &around.children {
            let line = format!(
                "{}  {}  {}",
                node_line(&child.unit.name, child.size),
                child.tags.join(" "),
                plural(child.interface.len(), "export")
            );
            rows.push(Row {
                heading: None,
                text: clip(format!(
                    "{}{}",
                    line,
                    if batch.contains(&child.unit.place) {
                        "  [body in this batch]"
                    } else {
                        ""
                    }
                )),
            });
        }
    }
    if let Some(decl) = &around.declared_by {
        rows.push(Row {
            heading: Some("declared by".to_string()),
            text: format!(
                "  {}:{}",
                rel(base, decl.unit.entry.as_deref().unwrap_or(&decl.unit.place)),
                decl.line.map_or(0, |line| line + 1)
            ),
        });
    }
    section(base, "out", &around.outgoing, &mut rows);
    if around.incoming.len() > GROUP_AT {
        rows.push(Row {
            heading: Some(heading("up", around.incoming.len())),
            text: String::new(),
        });
        for line in grouped(base, &around.incoming) {
            rows.push(Row {
                heading: None,
                text: format!("  {line}"),
            });
        }
    } else {
        section(base, "up", &around.incoming, &mut rows);
    }
    rows.push(Row {
        heading: None,
        text: boundary_line(base, &around.boundary),
    });
    rows
}

fn section(base: &std::path::Path, label: &str, edges: &[Edge], rows: &mut Vec<Row>) {
    if edges.is_empty() {
        rows.push(Row {
            heading: Some(format!("{label} (0)")),
            text: "  none".to_string(),
        });
        return;
    }
    rows.push(Row {
        heading: Some(heading(label, edges.len())),
        text: String::new(),
    });
    for edge in edges {
        rows.push(Row {
            heading: None,
            text: edge_line(base, edge),
        });
    }
}

// A path relative to the view's base, with slashes.
pub(crate) fn rel(base: &Path, path: &Path) -> String {
    let path = path.strip_prefix(base).unwrap_or(path);
    let text = path.to_string_lossy().replace('\\', "/");
    if text.is_empty() {
        ".".to_string()
    } else {
        text
    }
}

// Whether `place` sits at or under `root`.
pub(crate) fn within(root: &std::path::Path, place: &std::path::Path) -> bool {
    place == root
        || place
            .strip_prefix(root)
            .is_ok_and(|rest| !rest.as_os_str().is_empty())
}

// A count and its word: `1 file`, `3 files`.
pub(crate) fn plural(count: usize, word: &str) -> String {
    if count == 1 {
        format!("1 {word}")
    } else {
        format!("{count} {word}s")
    }
}

// Every item on one line, nothing counted away.
pub(crate) fn joined_all(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items.join("; ")
    }
}

// A list on one line, cut at a character budget with the rest counted.
pub(crate) fn joined(items: &[String]) -> String {
    const MAX: usize = 300;
    if items.is_empty() {
        return "none".to_string();
    }
    let mut out = String::new();
    let mut used = 0usize;
    for (at, item) in items.iter().enumerate() {
        let add = item.chars().count() + usize::from(at > 0) * 2;
        if used + add > MAX {
            let _ = write!(out, " [+{} more]", items.len() - at);
            break;
        }
        if at > 0 {
            out.push_str("; ");
        }
        out.push_str(item);
        used += add;
    }
    out
}

// A line over the view's own width: its tail counted, never a silent ellipsis.
pub(crate) fn clip(text: String) -> String {
    const MAX: usize = 400;
    let count = text.chars().count();
    if count <= MAX {
        return text;
    }
    let cut = text
        .char_indices()
        .nth(MAX)
        .map_or(text.len(), |(at, _)| at);
    format!("{}[+{}]", &text[..cut], count - MAX)
}

// A section's first line: `up (12):`.
pub(crate) fn heading(label: &str, count: usize) -> String {
    format!("{label} ({count}):")
}

// One interface item: `  pub fn rows(&self) -> Vec<Row>`.
pub(crate) fn item_line(text: &str) -> String {
    clip(format!("  {text}"))
}

// One child's first line: `  a/  3 files`, `  a.rs  40L`.
pub(crate) fn node_line(name: &str, size: Size) -> String {
    match size {
        Size::Files(n) => format!("  {name}/  {}", plural(n, "file")),
        Size::Lines(n) => format!("  {name}  {n}L"),
        Size::Unknown => format!("  {name}"),
    }
}

// One resolved reference: `  src/a/b.rs:12 imports B`, `  … (external)`.
pub(crate) fn edge_line(base: &Path, edge: &Edge) -> String {
    let mut line = format!(
        "  {}:{} imports {}",
        rel(base, &edge.at),
        edge.line + 1,
        joined(&edge.symbols)
    );
    if edge.to.is_none() {
        let _ = write!(line, "  {} (external)", edge.wrote);
    }
    if let Some(via) = edge.via.first() {
        let _ = write!(line, "  via {}", rel(base, via));
    }
    clip(line)
}

// Importers folded by directory, for a list too long to print whole.
pub(crate) fn grouped(base: &Path, edges: &[Edge]) -> Vec<String> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for edge in edges {
        let full = rel(base, &edge.at);
        let (dir, name) = match full.rsplit_once('/') {
            Some((dir, name)) => (format!("{dir}/"), name.to_string()),
            None => (String::new(), full),
        };
        map.entry(dir)
            .or_default()
            .push(format!("{name}:{}", edge.line + 1));
    }
    map.into_iter()
        .map(|(dir, files)| {
            let count = files.len();
            clip(format!("{dir} ({count} files): {}", files.join(", ")))
        })
        .collect()
}

// Where the walk stopped and how far it got.
pub(crate) fn boundary_line(base: &Path, b: &Boundary) -> String {
    let up = if b.no_above {
        "none".to_string()
    } else if b.complete {
        "complete".to_string()
    } else {
        match &b.stop {
            Some(dir) => format!("{} (budget)", rel(base, dir)),
            None => "stopped".to_string(),
        }
    };
    format!(
        "[scan: up→{up} | {}, {} looked at]",
        plural(b.levels, "level"),
        plural(b.files, "file")
    )
}
