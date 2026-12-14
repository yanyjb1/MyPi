// The page chassis and the list skeleton every filtered page shares.

mod blocks;
mod chassis;
mod kind;
mod picker;

pub use blocks::merge_ranges;
pub use chassis::{
    Filter, Hint, Panel, back, body_rows, bold, divider, fg, hints, list_keys, plain_key,
    read_lang, text,
};
pub use kind::{block_summary, role_color, role_label, split_role};
pub use picker::Picker;
