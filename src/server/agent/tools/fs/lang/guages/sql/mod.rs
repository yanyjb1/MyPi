// The SQL language: its sorter, its own scan, its parser, its formatter, its checker and its own stains. A script has no graph, no symbol index and no tests.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod highlight;
mod outline;
mod parse;

// What this language owes the registry: its name, its one suffix, its sorter, its parser, its formatter, its checker and its stains. SQL names no unit and declares no graph.
pub(crate) static LANGUAGE: Language = Language {
    name: "sql",
    dirs: &[],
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
