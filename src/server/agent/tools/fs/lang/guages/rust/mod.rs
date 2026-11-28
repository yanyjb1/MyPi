// The Rust language: its sorter, its own scan, its parser and its checker.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod facts;
mod format;
mod highlight;
mod layout;
mod relations;
mod scan;
mod table;
mod test;
mod view;

// What this language owes the registry: its name, its project marker, its sorter, the `::` relation index, the file-per-unit graph, cargo's parser, its own layout, its checker, its tests, and its own stains.
pub(crate) static LANGUAGE: Language = Language {
    name: "rust",
    markers: &["Cargo.toml"],
    suffixes: table::SUFFIXES,
    table: table::table,
    shape: table::shape,
    relations: Some(&relations::RELATIONS),
    hub: Some(&facts::HUB),
    source: true,
    format: Some(format::format),
    layout: Some(layout::layout),
    check: Some(check::CHECKER),
    test: Some(test::TESTS),
    highlight: Some(&highlight::HIGHLIGHT),
};
