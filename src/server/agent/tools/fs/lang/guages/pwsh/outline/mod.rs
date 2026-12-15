// The PowerShell structure: lexical scan and line table builder.

mod scan;
mod sort;

pub(super) use scan::{Code, Lit, Read, read};
pub(super) use sort::named;
pub(crate) use sort::{SUFFIXES, shape, table};
