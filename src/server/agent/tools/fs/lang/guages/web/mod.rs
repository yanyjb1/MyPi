// The web: one language over its six suffixes — a page, a stylesheet, a script — so that a query can cross all of them.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod fmt;
mod graph;
mod highlight;
mod outline;
mod symbols;

// The suffixes this language answers to; `js` comes first so a `javascript` fence falls back to the script highlighter.
pub(crate) const SUFFIXES: &[&str] = &["js", "mjs", "cjs", "html", "htm", "css"];

// What this language owes the registry: its name, the suffixes it answers to, its sorter, the tools it drives and its own stains. No source directory: a page's own directory is the only root it needs.
pub(crate) static LANGUAGE: Language = Language {
    name: "javascript",
    dirs: &[],
    suffixes: SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: Some(&symbols::RELATIONS),
    graph: Some(&graph::HUB),
    source: true,
    parse: Some(fmt::parse),
    format: Some(fmt::layout),
    check: Some(check::CHECKER),
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
