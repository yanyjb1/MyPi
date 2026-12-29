// Cross-process connection mechanics, one implementation per platform family.

mod dispatch;
#[cfg(unix)]
pub mod unix;
#[cfg(windows)]
pub mod windows;

pub use crate::ipc::endpoint::Kind;
pub use dispatch::{bind, connect, set_private, unlink};
#[cfg(unix)]
pub use unix::{Listener, Stream};
#[cfg(windows)]
pub use windows::{Listener, Stream};
