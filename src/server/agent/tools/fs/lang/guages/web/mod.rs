// The web: one language over its five suffixes — a page, a stylesheet, a script — so that a query can cross all of them.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod graph;
mod highlight;
mod outline;
mod parse;
mod symbols;

// The suffixes this language answers to.
pub(crate) const SUFFIXES: &[&str] = &["html", "htm", "css", "js", "mjs"];

// What this language owes the registry: its name, the suffixes it answers to, its sorter, the tools it drives and its own stains. No source directory: a page's own directory is the only root it needs.
pub(crate) static LANGUAGE: Language = Language {
    name: "web",
    dirs: &[],
    suffixes: SUFFIXES,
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
