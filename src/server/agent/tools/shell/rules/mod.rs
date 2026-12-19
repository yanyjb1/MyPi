// Compiled-in shell rule tables, one per dialect, and the matcher that reads them.

mod data;
mod eval;

pub(crate) use data::{Row, Table, is_rule_id, table};
pub(crate) use eval::{Record, line_matches, verb_index};
