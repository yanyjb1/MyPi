// The XML language: its sorter, its own scan, its parser and its own stains. A document has no graph, no checker and no formatter.

use crate::server::agent::tools::fs::lang::Language;

mod highlight;
mod outline;
mod parse;

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["xml", "svg", "plist", "xaml", "xsd", "xsl", "xslt", "xhtml"];

// What this language owes the registry: its name, its suffix, its table, its parser and its stains. XML names no unit, and a commit leaves it as the model wrote it.
pub(crate) static LANGUAGE: Language = Language {
    name: "xml",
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
