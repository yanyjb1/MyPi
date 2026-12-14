// The slash commands this front end knows: metadata, table and workspace preparation.

mod meta;
mod prepare;
mod table;

pub use meta::{Arg, Call, CommandMeta, Done, Write, path_shaped, word, word_index};
pub(crate) use prepare::payload;
pub use table::{TABLE, lookup, slot, split, wants};
