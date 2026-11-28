// The YAML language: its sorter, its own scan, its parser and its own stains. A document has no graph, no checker and no layout.

use crate::server::agent::tools::fs::lang::Language;

mod format;
mod highlight;
mod scan;
mod table;

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["yml", "yaml"];

// What this language owes the registry: its name, its suffixes, its table, its parser and its stains. YAML names no project marker and no unit, and a commit leaves it as the model wrote it.
pub(crate) static LANGUAGE: Language = Language {
    name: "yaml",
    markers: &[],
    suffixes: SUFFIXES,
    table: table::table,
    shape: table::shape,
    relations: None,
    hub: None,
    source: true,
    format: Some(format::format),
    layout: None,
    check: None,
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
