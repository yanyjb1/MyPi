// The slash commands this front end knows: metadata and table.

mod meta;
mod table;

pub use meta::{Arg, Call, CommandMeta, Done, Write, path_shaped, word, word_index};
pub use table::{TABLE, lookup, slot, split, wants_chars};
