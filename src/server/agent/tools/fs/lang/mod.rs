// The sorter registry: a suffix names a language, and a language answers one line table.

pub(crate) mod graph;
mod guages;
mod registry;
mod table;
pub(crate) mod verdict;

pub(crate) use registry::{
    Checker, Highlight, Ink, Language, ModuleGraph, Parser, Relation, Row, Source, Stained,
    SymbolIndex, Tests, checker, code_memo, files, format, module_graph, named, owner, parse,
    shape, spans, stains, suffixes, table, tests, trees, units,
};
pub(crate) use table::{Line, Table};
