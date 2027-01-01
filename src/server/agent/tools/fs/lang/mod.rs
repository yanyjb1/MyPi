// The sorter registry: a suffix names a language, and a language answers one line table.

pub(crate) mod graph;
mod guages;
mod registry;
mod table;
pub(crate) mod verdict;

pub(crate) use guages::markdown::{ClosedFence, FenceWatch};
pub(crate) use registry::{
    Checker, Highlight, Ink, Language, ModuleGraph, Parser, Relation, Row, Source, Stained,
    SymbolIndex, Tests, checker, code_memo, format, module_graph, named, owner, parse, root, shape,
    spans, stain_line, stains, suffixes, table, temp, tests, units, within,
};
pub(crate) use table::{Line, Table};
