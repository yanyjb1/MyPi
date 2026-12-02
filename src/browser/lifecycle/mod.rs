// The process-wide browser: when it exists, and how it ends.

mod idle;
#[cfg(unix)]
mod signal;
mod state;
mod timer;

pub(crate) use idle::touch;
pub use state::{Setup, shutdown};
pub(crate) use state::{bring_to_front, seat_of};
