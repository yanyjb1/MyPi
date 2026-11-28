// The sorter registry: a suffix names a language, and a language answers one line table.

pub(crate) mod graph;
mod guages;
mod registry;
mod table;
pub(crate) mod verdict;

pub(crate) use registry::{
    Checker, Format, Highlight, Hub, Ink, Language, Relation, Relations, Row, Source, Stained,
    Tests, checker, files, format, hub, layout, owner, shape, spans, stains, suffixes, table,
    tests, trees, units,
};
pub(crate) use table::{Line, Table};
