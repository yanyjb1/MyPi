// The TypeScript structure: lexical scan, sorting, and table entry.

mod entry;
mod scan;
mod sort;

pub(super) use entry::named;
pub(crate) use entry::{SUFFIXES, shape, table};
pub(super) use scan::{Lit, Read, read};
