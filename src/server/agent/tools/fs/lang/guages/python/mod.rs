// The Python language: its sorter, its own scan, its relations, its module graph, its parser, its checker and its tests.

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

// What this language owes the registry: its name, its markers, its sorter, its relation index, its module graph, its parser, its layout, its checker, its tests, and its own stains.
pub(crate) static LANGUAGE: Language = Language {
    name: "python",
    markers: &["pyproject.toml", "setup.cfg", "setup.py"],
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
