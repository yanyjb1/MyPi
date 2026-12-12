// The mcp tool: its backend seam, its server table, and the one tool that reaches both.

pub(crate) mod bridge;
pub(crate) mod setup;
mod stdio;
pub(crate) mod sync;
mod tool;

pub(crate) use tool::TOOL;
