// The PowerShell 7 language: its sorter, its own scan, its symbols, its module graph, its parser, its formatter, its checker, its Pester tests and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod graph;
mod highlight;
mod outline;
mod parse;
mod symbols;
mod test;

// What this language owes the registry: its name, the source directories it names, its suffixes, its sorter, its symbol index, its folder-rooted graph, its parser, its formatter, its checker, its Pester tests and its own stains. A script, a module body and a manifest all answer alike.
pub(crate) static LANGUAGE: Language = Language {
    name: "pwsh",
    dirs: &[],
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
