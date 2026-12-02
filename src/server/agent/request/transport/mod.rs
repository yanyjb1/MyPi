// Sending one call through the session's worker child.

pub mod client;
mod send;
pub mod worker;

pub(crate) use send::send;
