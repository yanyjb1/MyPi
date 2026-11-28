// The notebook language: its sorter, its parser, its checker and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod highlight;
mod scan;
mod table;

// What this language owes the registry: its name, its suffix, its table, its parser, its checker and its stains. It names no project marker and no graph: a notebook is located, never modelled, so a directory of notebooks is no tree of its own.
pub(crate) static LANGUAGE: Language = Language {
    name: "ipynb",
    markers: &[],
    suffixes: table::SUFFIXES,
    table: table::table,
    shape: table::shape,
    relations: None,
    hub: None,
    source: true,
    format: Some(format::format),
    layout: None,
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
