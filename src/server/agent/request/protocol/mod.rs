// The wire: protocol ids, the shapes one call takes, and what a decode hands back.

pub mod blocks;
mod contract;
pub mod openai;
pub mod sse;
pub mod stitch;
pub mod stream;
mod verdict;

pub(crate) use contract::build;
pub use contract::{Endpoint, Output, Protocol, ProtocolRequest, WireRequest};
pub(crate) use verdict::{broken_calls, fault, silence};
