// Atomic command splitter for POSIX shells and PowerShell.

mod posix;
mod pwsh;
mod types;

pub(crate) use types::{Atom, Dialect, parse};
