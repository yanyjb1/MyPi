// The Lua language: its sorter, its own scan, its parser, its formatter, its checker and its own stains. A script has no graph, no symbol index and no tests.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod fmt;
mod highlight;
mod outline;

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
    parse: Some(fmt::parse),
    format: Some(fmt::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
