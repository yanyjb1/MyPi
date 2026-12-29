// Anthropic Messages API: its own wire body and its own SSE decode.

mod dialect;
pub mod stream;

pub use dialect::Messages;
