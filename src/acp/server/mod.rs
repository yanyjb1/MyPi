// ACP v1 stdio server exposing MyPi's local IPC session service to external ACP clients.

mod bridge;
mod events;
mod ipc;
mod methods;
mod state;

pub use bridge::run;
