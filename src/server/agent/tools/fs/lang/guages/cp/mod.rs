// The CP language: one domain over both halves — C is the half without types and namespaces, C++ the half with them — with one sorter for both.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod format;
mod graph;
mod highlight;
mod outline;
mod parse;
mod symbols;

// What this language owes the registry: its name, the source directories it names, one sorter reading C++'s grammar, the `::` relation index, the file-per-unit graph, the two clang tools and its own stains. It has no tests: CP carries none of its own.
pub(crate) static LANGUAGE: Language = Language {
    name: "c++",
    dirs: &["src", "include"],
    suffixes: outline::SUFFIXES,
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
