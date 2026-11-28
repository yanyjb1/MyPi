// The R language: its sorter, its own scan, its relations, its parser, its tests and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod format;
mod highlight;
mod layout;
mod relations;
mod scan;
mod table;
mod test;

// What this language owes the registry: its name, its sorter, its relation index, its parser, its layout, its tests and its stains. R names a package by `DESCRIPTION` alone, and the marker registry claims a directory only for a language with a graph; this one has none, so it claims nothing.
pub(crate) static LANGUAGE: Language = Language {
    name: "r",
    markers: &[],
    suffixes: table::SUFFIXES,
    table: table::table,
    shape: table::shape,
    relations: Some(&relations::RELATIONS),
    hub: None,
    source: true,
    format: Some(format::format),
    layout: Some(layout::layout),
    check: None,
    test: Some(test::TESTS),
    highlight: Some(&highlight::HIGHLIGHT),
};
