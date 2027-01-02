// The Diff / Patch language: its sorter and its own stains. Read-only: no parser, no formatter, no checker, no graph.

use crate::server::agent::tools::fs::lang::Language;

mod highlight;
mod outline;

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["diff", "patch"];

// What this language owes the registry: its name, its suffixes, its table and its stains.
pub(crate) static LANGUAGE: Language = Language {
    name: "diff",
    dirs: &[],
    suffixes: SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: None,
    graph: None,
    source: true,
    parse: None,
    format: None,
    check: None,
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
