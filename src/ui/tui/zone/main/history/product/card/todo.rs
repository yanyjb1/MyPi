// todo: one line per call; the checklist itself is pinned under the transcript.

use ratatui::style::Modifier;
use serde_json::Value;

use super::super::super::Val;
use super::super::super::row::{Ink, Row, Run};
use super::{Args, State, ToolOutcome, error_under, head};
use crate::ui::tui::theme::fixed;

// The one row an exchange leaves: its state, its operation, and what it left behind.
pub(crate) fn marker(args: &Args<'_>, outcome: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let op = args.op();
    let done = args.flag("done").unwrap_or(true);
    let mut runs = head(State::of(outcome), "Todo");
    if !op.is_empty() {
        let word = if op == "tick" && !done { "untick" } else { &op };
        runs.push(Run::fixed(format!(" {word}"), fixed::MUTED));
        if op == "tick" {
            marker_tick(&mut runs, args, outcome, done);
        }
    }
    if let Some(meta) = meta(&op, outcome) {
        runs.push(Run::fixed(format!(" {meta}"), fixed::DIM));
    }
    let mut out = vec![Row::line(runs)];
    out.extend(error_under(outcome));
    out
}

// The numbers a tick names, then the text of each, crossed out when it was a tick.
fn marker_tick(runs: &mut Vec<Run>, args: &Args<'_>, outcome: Option<ToolOutcome<'_>>, done: bool) {
    let ids: Vec<u64> = args
        .value()
        .map(|value| {
            value
                .arr("ids")
                .iter()
                .filter_map(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()))
                .collect()
        })
        .unwrap_or_default();
    if ids.is_empty() {
        return;
    }
    let list = ids
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    runs.push(Run::fixed(format!(" {list}"), fixed::MUTED));
    let Some(items) = items_of(outcome) else {
        return;
    };
    let texts: Vec<&str> = ids
        .iter()
        .filter_map(|id| usize::try_from(*id).ok()?.checked_sub(1))
        .filter_map(|at| items.get(at)?.opt_str("text"))
        .collect();
    if texts.is_empty() {
        return;
    }
    let attrs = if done {
        Modifier::CROSSED_OUT
    } else {
        Modifier::empty()
    };
    runs.push(Run::fixed(": ", fixed::DIM));
    runs.push(Run::with(
        texts.join("; "),
        Some(Ink::Fixed(fixed::DIM)),
        attrs,
    ));
}

// What the call did to the list, from the result it produced.
fn meta(op: &str, outcome: Option<ToolOutcome<'_>>) -> Option<String> {
    let items = items_of(outcome)?;
    let total = items.len();
    let done = items.iter().filter(|item| item.bool("done")).count();
    Some(match op {
        "set" if total == 0 => "cleared".to_string(),
        "set" => format!("· {total} items"),
        _ => format!("· {done}/{total}"),
    })
}

fn items_of<'a>(outcome: Option<ToolOutcome<'a>>) -> Option<&'a [Value]> {
    outcome?
        .details?
        .get("items")?
        .as_array()
        .map(Vec::as_slice)
}
