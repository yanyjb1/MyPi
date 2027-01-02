// The Ruby language (T2): its sorter, its parser, its formatter, its checker, and its own stains. No module graph or symbol index.

use crate::server::agent::tools::fs::lang::Language;

mod check;
mod fmt;
mod highlight;
mod outline;

// What this language owes the registry: its name, source directories, suffixes, sorter, parser, formatter, checker, and stains.
pub(crate) static LANGUAGE: Language = Language {
    name: "ruby",
    dirs: &["lib", "app", "spec", "test"],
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
