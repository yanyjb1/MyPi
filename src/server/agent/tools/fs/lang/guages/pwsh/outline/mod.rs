// The PowerShell structure: the read of a text and the line table built on it.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Line, Table};

mod scan;
mod sort;

pub(super) use scan::{Code, Lit, Read, read};

// The suffixes this sorter answers to: a script, a module body, and a module manifest.
pub(crate) const SUFFIXES: &[&str] = &["ps1", "psm1", "psd1"];

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let read = read(text);
    let blocks = sort::blocks(&read.code);
    let mut table = Table::new(raw.len(), &super::LANGUAGE);
    sort::pieces(&raw, &read.code, &mut table);
    sort::hats(&raw, &read, &mut table);
    sort::control(&blocks, &mut table);
    table
}

// The kind of piece a line opens: a function, a class or an enum.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    sort::shape(line)
}

// The name a piece binds, read back from the label `shape` was handed.
pub(super) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let name = label.rsplit_once(' ')?.0;
    (!name.is_empty()).then_some(name)
}
