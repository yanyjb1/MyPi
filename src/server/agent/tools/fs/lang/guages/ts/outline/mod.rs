// The TypeScript/TSX/JSX structure: lexical scan, sorting, and table entry.

mod entry;
mod jsx;
mod scan;
mod sort;

pub(super) use entry::named;
pub(crate) use entry::{SUFFIXES, shape, table};
pub(super) use scan::{Lit, Read, is_jsx, read};
