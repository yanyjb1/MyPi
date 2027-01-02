// The Makefile language: its sorter, its parser and its own stains. A file has no graph, no checker and no formatter.

use crate::server::agent::tools::fs::lang::Language;

mod highlight;
mod outline;
mod parse;

// The suffixes this sorter answers to; exact `Makefile`, `makefile`, and `GNUmakefile` names are also claimed by the registry.
pub(crate) const SUFFIXES: &[&str] = &["mk", "mak"];

// What this language owes the registry: its name, its suffixes, its table, its parser and its stains.
pub(crate) static LANGUAGE: Language = Language {
    name: "makefile",
    dirs: &[],
    suffixes: SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: None,
    graph: None,
    source: true,
    parse: Some(parse::format),
    format: None,
    check: None,
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
