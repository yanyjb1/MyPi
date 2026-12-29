// ACP client mode: drives an external ACP agent through MyPi's local IPC protocol.

mod bridge;
mod events;
mod host;
mod rpc;
mod state;
mod translate;

pub use bridge::{AcpServer, start};
