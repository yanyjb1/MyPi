// The R language: its sorter, its own scan, its symbols, its parser, its tests and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod highlight;
mod outline;
mod parse;
mod symbols;
mod test;

// What this language owes the registry: its name, its sorter, its symbol index, its parser, its formatter, its checker, its tests and its stains. R names a package by `DESCRIPTION` alone, and the marker registry claims a directory only for a language with a graph; this one has none, so it claims nothing.
pub(crate) static LANGUAGE: Language = Language {
    name: "r",
    markers: &[],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: Some(&symbols::RELATIONS),
    graph: None,
    source: true,
    parse: Some(parse::format),
    format: Some(format::layout),
    check: Some(check::CHECKER),
    test: Some(test::TESTS),
    highlight: Some(&highlight::HIGHLIGHT),
};
