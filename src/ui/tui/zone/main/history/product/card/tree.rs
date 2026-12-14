// Tree rows: a branch per entry, its children under the spine.

use super::super::super::row::{Row, Run};
use crate::ui::tui::theme::fixed;

const BRANCH: &str = "|-- ";
const LAST: &str = "'-- ";
const SPINE: &str = "|   ";
const BLANK: &str = "    ";

// One entry of a tree.
pub(crate) fn entry(last: bool, runs: Vec<Run>) -> Row {
    prefixed(if last { LAST } else { BRANCH }, runs)
}

// One child line under an entry; `last` is the entry's own position.
pub(crate) fn child(last: bool, runs: Vec<Run>) -> Row {
    prefixed(if last { BLANK } else { SPINE }, runs)
}

fn prefixed(lead: &str, runs: Vec<Run>) -> Row {
    let mut out = Vec::with_capacity(runs.len() + 1);
    out.push(Run::fixed(lead, fixed::DIM));
    out.extend(runs);
    Row::line(out)
}

// A muted value, for the text after a branch.
pub(crate) fn value(text: impl Into<String>) -> Run {
    Run::fixed(text, fixed::MUTED)
}
