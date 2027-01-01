// The front end's half of the wire: one session, one connection, one structural window.

mod session;
mod structure;
mod up;

pub use crate::ipc::contract::Frame;
pub use crate::ipc::endpoint::Endpoint;
pub use session::Session;
pub use structure::{Structure, Turn, ranges_of};
