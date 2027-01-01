// mypi — a terminal coding agent: session service, agent loop, TUI.
// The module graph is a contract enforced by `tests/architecture.rs`.

#[cfg(feature = "acp")]
pub mod acp;
pub mod ansi;
pub mod bench;
#[cfg(feature = "browser")]
pub mod browser;
pub mod cli;
pub mod git;
pub mod i18n;
pub mod ipc;
pub mod platform;
pub mod server;
pub mod ui;
