// The shell language: its sorter, its own scan, its relations, its module graph, its parser, its layout, its checker and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod facts;
mod format;
mod highlight;
mod layout;
mod relations;
mod scan;
mod table;

// What this language owes the registry: its name, its suffixes, its sorter, its relation index, its folder-rooted graph, its parser, its layout, its checker and its own stains. A shell has no test runner of its own, so the test slot stays empty.
pub(crate) static LANGUAGE: Language = Language {
    name: "sh",
    markers: &[],
    suffixes: table::SUFFIXES,
    table: table::table,
    shape: table::shape,
    relations: Some(&relations::RELATIONS),
    hub: Some(&facts::HUB),
    source: true,
    format: Some(format::format),
    layout: Some(layout::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};