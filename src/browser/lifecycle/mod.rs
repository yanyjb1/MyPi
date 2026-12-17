// The process-wide browser: when it exists, and how it ends.

mod idle;
#[cfg(unix)]
mod signal;
mod state;
mod timer;

pub(crate) use idle::touch;
pub(crate) use state::seat_of;
pub use state::{Setup, shutdown};
