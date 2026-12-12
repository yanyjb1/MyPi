// The Lua language: its sorter, its own scan, its parser, its formatter, its checker and its own stains. A script has no graph, no symbol index and no tests.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod highlight;
mod outline;
mod parse;

// What this language owes the registry: its name, its one suffix, its sorter, its parser, its formatter, its checker and its stains. Lua names no unit and declares no graph.
pub(crate) static LANGUAGE: Language = Language {
    name: "lua",
    dirs: &[],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: None,
    graph: None,
    source: true,
    parse: Some(parse::gate),
    format: Some(format::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
