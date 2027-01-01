// The Markdown language: its sorter, its references, its note graph, its narration and its own stains.

use crate::server::agent::tools::fs::lang::Language;

mod graph;
mod highlight;
mod outline;

pub(crate) use highlight::{ClosedFence, FenceWatch};

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["md", "markdown"];

// What this language owes the registry: its name, the source directories it names, its suffixes, its sorter, the note graph and its stains. It has no parser, checker or tests: a document is never laid out by a tool.
pub(crate) static LANGUAGE: Language = Language {
    name: "markdown",
    dirs: &[],
    suffixes: SUFFIXES,
    table: outline::table,
    shape: outline::shape,
    symbols: None,
    graph: Some(&graph::HUB),
    source: false,
    parse: None,
    format: None,
    check: None,
    test: None,
    highlight: Some(&highlight::HIGHLIGHT),
};
