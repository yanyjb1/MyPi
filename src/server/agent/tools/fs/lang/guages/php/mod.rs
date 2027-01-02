// The PHP 8+ language: its sorter, its symbols, its module graph, its parser, its formatter, its checker, and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod fmt;
mod graph;
mod highlight;
mod outline;
mod symbols;

// What this language owes the registry: its name, source directories, suffixes, sorter, symbols, graph, parser, formatter, checker, and stains.
pub(crate) static LANGUAGE: Language = Language {
    name: "php",
    dirs: &["src", "app", "lib", "tests"],
    suffixes: outline::SUFFIXES,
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
