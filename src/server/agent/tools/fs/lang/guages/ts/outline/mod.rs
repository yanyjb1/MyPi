// The TypeScript structure: the read of a text and the line table built on it.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Line, Table};

mod scan;
mod sort;

pub(super) use scan::{Lit, Read, read};

// The suffixes this sorter answers to. A JSX or React file is another language's affair and is claimed by none of these.
pub(crate) const SUFFIXES: &[&str] = &["ts", "mts", "cts"];

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let read = read(text);
    let mut table = Table::new(read.raw.len(), &super::LANGUAGE);
    sort::pieces(&read.raw, &read.code, &mut table);
    sort::hats(&read, &mut table);
    sort::members(&read.raw, &read.code, &mut table);
    sort::control(&read.code, &mut table);
    table
}

// The kind of piece a line opens.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    sort::shape(line)
}

// The name a piece binds, read back from the label `shape` was handed. A specifier names a module rather than binding a name, so it has none.
pub(super) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let (name, kind) = label.rsplit_once(' ')?;
    matches!(
        kind,
        "fn" | "class" | "interface" | "type" | "enum" | "namespace" | "method" | "const"
    )
    .then_some(name)
}
