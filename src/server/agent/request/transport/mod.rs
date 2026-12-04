// Sending one call on the session's own connection.

pub mod client;
pub mod headers;
pub mod link;
mod send;

pub(crate) use send::send;
