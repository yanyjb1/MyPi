// The Typst language: its sorter, its own scan, its symbols, its module graph, its parser, its formatter, its checker and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod graph;
mod highlight;
mod outline;
mod parse;
mod symbols;

// What this language owes the registry: its name, its suffix, its sorter, its symbol index, its file graph, its pure-text parser, its formatter, its checker and its own stains. Typst ships no test runner, so that slot stays empty.
pub(crate) static LANGUAGE: Language = Language {
    name: "typst",
    dirs: &[],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: Some(&symbols::RELATIONS),
    graph: Some(&graph::HUB),
    source: true,
    parse: Some(parse::gate),
    format: Some(format::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
