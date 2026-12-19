// The fs family: files read, searched, and edited through unified `item` and `skeleton` concepts, backed by language plugins.
// Line numbers and byte offsets stay far below integer limits; these casts are intentional.
#![allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation
)]

// Language plugins & process gate.
pub(crate) mod gate;
pub(crate) mod lang;

// Shared semantic core: structural items, skeleton/source projection, text primitives, and write licensing.
pub(crate) mod item;
pub(crate) mod license;
pub(crate) mod skeleton;
pub(crate) mod text;

// Shared write transaction, receipt renderer, and batch audit engine.
pub(crate) mod audit;
pub(crate) mod receipt;
pub(crate) mod transaction;

// Tool entry points (FS family).
pub(crate) mod edit;
pub(crate) mod grep;
pub(crate) mod read;
pub(crate) mod splice;
pub(crate) mod write;
