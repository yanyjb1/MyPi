// The Rust language plugin: reference template for all 8 language slots.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod fmt;
mod graph;
mod highlight;
mod outline;
mod symbols;
mod test;

pub(crate) static LANGUAGE: Language = Language {
    name: "rust",
    dirs: &["src", "examples", "tests", "benches"],
    suffixes: outline::SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: Some(&symbols::RELATIONS),
    graph: Some(&graph::HUB),
    source: true,
    parse: Some(fmt::parse),
    format: Some(fmt::layout),
    check: Some(check::CHECKER),
    test: Some(test::TESTS),
    highlight: Some(&highlight::HIGHLIGHT),
};
