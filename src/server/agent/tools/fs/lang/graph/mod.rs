// The module graph machine: what one unit's neighbourhood looks like, and how it is printed. It knows no language: a `ModuleGraph` supplies every fact, this layer only aggregates.

pub(crate) mod builder;
pub(crate) mod importers;
pub(crate) mod loader;
mod types;
pub(crate) mod view;

pub(crate) use builder::{build, unit};
pub(crate) use loader::Loader;
pub(crate) use types::{
    Around, Boundary, Child, Decl, Domain, Edge, RawEdge, Scope, Size, Subject, Unit,
};
pub(crate) use view::render;
