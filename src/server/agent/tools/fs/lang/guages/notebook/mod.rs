// The notebook language: its sorter, its parser, its formatter, its checker and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod fmt;
mod highlight;
mod outline;

// What this language owes the registry: its name, its suffix, its table, its parser, its formatter, its checker and its stains. No graph: a notebook is located, never modelled.
pub(crate) static LANGUAGE: Language = Language {
    name: "ipynb",
    dirs: &[],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: None,
    graph: None,
    source: true,
    parse: Some(fmt::parse),
    format: Some(fmt::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
