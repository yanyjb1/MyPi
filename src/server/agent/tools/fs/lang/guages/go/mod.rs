// The Go language: its sorter, its own scan, its symbols, its module graph, its parser, its checker and its tests.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod graph;
mod highlight;
mod outline;
mod parse;
mod symbols;
mod test;

// What this language owes the registry: its name, the source directories it names, its sorter, its symbol index, its module graph, its parser, its formatter, its checker, its tests, and its own stains.
pub(crate) static LANGUAGE: Language = Language {
    name: "go",
    dirs: &["cmd", "internal", "pkg"],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: Some(&symbols::RELATIONS),
    graph: Some(&graph::HUB),
    source: true,
    parse: Some(parse::format),
    format: Some(format::layout),
    check: Some(check::CHECKER),
    test: Some(test::TESTS),
    highlight: Some(&highlight::HIGHLIGHT),
};
