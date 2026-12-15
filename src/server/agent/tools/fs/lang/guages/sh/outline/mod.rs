// The shell's structure: dialect detection, lexical scan, and line table builder.

mod scan;
mod shebang;
mod sort;

pub(super) use scan::{Code, Lit, Read, read};
pub(crate) use shebang::SUFFIXES;
pub(super) use shebang::{Dialect, dialect};
pub(super) use sort::named;
pub(crate) use sort::{shape, table};
