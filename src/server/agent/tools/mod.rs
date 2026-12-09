// Tools. The root declares modules; everything is reached by its own path.

mod cd;
pub mod contract;
mod docs;
pub(crate) mod engine;
pub(crate) mod fs;
mod kairos;
pub(crate) mod mcp;
pub(crate) mod memo;
pub(crate) mod registry;
#[cfg(feature = "browser")]
pub(crate) mod search;
mod shell;
pub(crate) mod skill;
pub(crate) mod spec;
pub(crate) mod subagent;
mod summary;
pub(crate) mod workspace;

#[cfg(feature = "browser")]
pub(crate) mod browser;
