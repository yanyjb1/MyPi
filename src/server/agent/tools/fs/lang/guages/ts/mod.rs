// The TypeScript language: its sorter, its own scan, its symbols, its module graph, its syntax gate, its formatter, its two judges and its node tests.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod graph;
mod highlight;
mod outline;
mod parse;
mod symbols;
mod test;

// What this language owes the registry. Only pure TypeScript is claimed: a React or JSX file belongs to no suffix here.
pub(crate) static LANGUAGE: Language = Language {
    name: "ts",
    markers: graph::MARKERS,
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: Some(&symbols::RELATIONS),
    graph: Some(&graph::HUB),
    source: true,
    parse: Some(parse::judge),
    format: Some(format::layout),
    check: Some(check::CHECKER),
    test: Some(test::TESTS),
    highlight: Some(&highlight::HIGHLIGHT),
};
