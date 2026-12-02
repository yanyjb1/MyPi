// The notebook language: its sorter, its parser, its formatter, its checker and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod highlight;
mod outline;
mod parse;

// What this language owes the registry: its name, its suffix, its table, its parser, its formatter, its checker and its stains. It names no project marker and no graph: a notebook is located, never modelled, so a directory of notebooks is no tree of its own.
pub(crate) static LANGUAGE: Language = Language {
    name: "ipynb",
    markers: &[],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: None,
    graph: None,
    source: true,
    parse: Some(parse::format),
    format: Some(format::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
