// The input zone: editor, history, statusline, submit, command routing.

mod claim;
pub mod command;
mod ctx;
mod editor;
mod exit;
mod frame;
mod hook;
mod intent;
mod notice;
mod queue;
mod render;
mod semantics;
mod statusline;
mod submit;
mod zone;

pub use ctx::{Ctx, Currency};
pub use exit::ExitRequest;
pub use notice::Notice;
pub use zone::InputZone;
