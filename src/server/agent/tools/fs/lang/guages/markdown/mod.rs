// The Markdown language: its sorter, its references, its note graph, its narration and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod facts;
mod highlight;
mod links;
mod table;
mod view;

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["md", "markdown"];

// What this language owes the registry: its name, its suffixes, its sorter, the note graph and its stains. It names no project marker — a directory holding notes is a tree of its own — and it has no parser, checker or tests: a document is never laid out by a tool.
pub(crate) static LANGUAGE: Language = Language {
    name: "markdown",
    markers: &[],
    suffixes: SUFFIXES,
    table: table::table,
    shape: table::shape,
    relations: None,
    hub: Some(&facts::HUB),
    source: false,
    format: None,
    layout: None,
    check: None,
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
