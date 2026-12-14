// The editor: text buffer, history ring, undo stack, paste markers and word separators.

mod buf;
mod history;
mod paste;
mod separators;
mod undo;

pub use buf::{Editor, Effect};
pub use history::History;
