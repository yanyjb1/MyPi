// The Typst relations: where a top-level `#let` binds a name, in one file or across the workspace.

use std::path::Path;

use super::outline;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::{Relation, Row, Source, SymbolIndex};

// How the Typst relations read: a name, declared by a `#let`.
pub(crate) const RELATIONS: SymbolIndex = SymbolIndex { scan };

// Definitions one file lists before the rest fold into a count.
const MEMBERS: usize = 12;

// The rows a query answers: where a name is defined, or nothing at all.
fn scan(sources: &[Source], root: &Path, query: &str, _loader: &Loader) -> Relation {
    let Some(name) = ident(query) else {
        return empty();
    };
    let mut rows: Vec<Row> = Vec::new();
    let mut used: Vec<usize> = Vec::new();
    for (at, src) in sources.iter().enumerate() {
        let lines: Vec<&str> = src.text.lines().collect();
        let mut mine: Vec<usize> = Vec::new();
        for (index, line) in src.table.pieces() {
            if outline::shape(line) != Some("script") {
                continue;
            }
            let Some(text) = lines.get(index) else {
                continue;
            };
            if outline::let_name(text).as_deref() == Some(name) {
                mine.push(index);
            }
        }
        if mine.is_empty() {
            continue;
        }
        used.push(at);
        let label = view::rel(root, src.path);
        for index in mine.iter().take(MEMBERS) {
            let text = lines.get(*index).map_or("", |line| line.trim());
            rows.push(Row {
                heading: None,
                text: format!("  {label}:{}  {text}", index + 1),
            });
        }
        if mine.len() > MEMBERS {
            rows.push(Row {
                heading: None,
                text: format!("  [+{} more]", mine.len() - MEMBERS),
            });
        }
    }
    if rows.is_empty() {
        return empty();
    }
    let mut out: Vec<Row> = vec![Row {
        heading: Some(format!("[x-ray] {name}")),
        text: String::new(),
    }];
    out.extend(rows);
    Relation { rows: out, used }
}

// A name in Typst's own spelling: letters, digits, the underscores and hyphens a `#let` allows.
fn ident(query: &str) -> Option<&str> {
    let query = query.trim();
    let mut chars = query.chars();
    let first = chars.next()?;
    if !(first.is_alphabetic() || first == '_') {
        return None;
    }
    chars
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
        .then_some(query)
}

// No rows for a query that names nothing here.
fn empty() -> Relation {
    Relation {
        rows: Vec::new(),
        used: Vec::new(),
    }
}
