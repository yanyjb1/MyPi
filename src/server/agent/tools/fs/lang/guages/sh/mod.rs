// The shell language: its sorter, its own scan, its symbols, its module graph, its parser, its formatter, its checker and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod graph;
mod highlight;
mod outline;
mod parse;
mod symbols;

// What this language owes the registry: its name, the source directories it names, its suffixes, its sorter, its symbol index, its folder-rooted graph, its parser, its formatter, its checker and its own stains. A shell has no test runner of its own, so the test slot stays empty.
pub(crate) static LANGUAGE: Language = Language {
    name: "sh",
    dirs: &[],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: Some(&symbols::RELATIONS),
    graph: Some(&graph::HUB),
    source: true,
    parse: Some(parse::format),
    format: Some(format::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
