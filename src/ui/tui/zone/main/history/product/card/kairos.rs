// kairos: a card per started task, one line per inquiry.

use serde_json::Value;

use super::super::super::Val;
use super::super::super::row::{Row, Run};
use super::super::super::spans::Spans;
use super::frame::Canvas;
use super::tree;
use super::{
    Body, Section, State, ToolBlock, ToolOutcome, ToolRenderer, body, command_rows, error_under,
    failed_section, head, one_line,
};
use crate::ui::tui::theme::fixed;

// The one-line forms; a starting call draws a card per task, and `result` takes the plain card.
pub(crate) fn inline(b: &ToolBlock<'_>) -> Option<Vec<Row>> {
    let op = b.args.op();
    if op == "result" {
        return None;
    }
    if matches!(op.as_str(), "now" | "after" | "every") {
        return Some(cards(b, &op));
    }
    let state = State::of(b.result);
    let mut out = Vec::new();
    let runs = match op.as_str() {
        "list" => {
            out.extend(listing(b.result));
            head(state, "Kairos-Inquiry")
        }
        "status" => {
            let mut runs = head(state, "Kairos-Inquiry");
            runs.push(Run::fixed(format!(": {}", status(b.result)), fixed::MUTED));
            runs
        }
        _ => {
            let mut runs = head(state, "Kairos-Rescind");
            let id = b.args.text("id").unwrap_or_default();
            let note = if state == State::Ok {
                format!(": {id} canceled")
            } else {
                format!(": {id}")
            };
            runs.push(Run::fixed(note, fixed::MUTED));
            runs
        }
    };
    out.extend(error_under(b.result));
    out.insert(0, Row::line(runs));
    Some(out)
}

pub(crate) struct Payload;

impl ToolRenderer for Payload {
    fn title(&self, b: &ToolBlock<'_>) -> Option<String> {
        (b.args.op() == "result")
            .then(|| format!("result of {}", b.args.text("id").unwrap_or_default()))
    }

    fn call_body(&self, _b: &ToolBlock<'_>) -> Vec<Row> {
        Vec::new()
    }

    fn result_sections(&self, _b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        if let Some(failed) = failed_section(&o) {
            return failed;
        }
        Section::one(body(o.text, Body::Out))
    }
}

// One card per task: the task's own command below the header, its receipt under a seam.
fn cards(b: &ToolBlock<'_>, op: &str) -> Vec<Row> {
    let tasks = b.args.items("tasks");
    if tasks.is_empty() {
        return vec![Row::line(head(State::of(b.result), "Kairos"))];
    }
    let mut out = Vec::new();
    for (index, item) in tasks.iter().enumerate() {
        let state = State::of_item(b.result, index);
        let mut runs = head(state, "Kairos");
        if index == 0
            && let Some(intent) = b.intent.filter(|one| !one.trim().is_empty())
        {
            runs.push(Run::fixed(format!(": {}", one_line(intent)), fixed::MUTED));
        }
        let command = item.opt_str("kind").is_none_or(|kind| kind == "command");
        let spans = if command {
            Spans::from_value(
                receipt_of(b.result, index).and_then(|one| one.get("memo")),
                b.syntax,
            )
        } else {
            Spans::default()
        };
        let mut sections = Section::one(command_rows(item.str("content"), &spans, command));
        let tail = receipt(item, op, b.result, index);
        if !tail.is_empty() {
            sections.push(Section {
                label: None,
                lines: tail,
            });
        }
        out.extend(Canvas::new(state.edge(), state.bg(), b.width).lay(
            Row::line(runs),
            sections,
            b.expanded,
            b.result.is_none_or(|o| o.ok.is_none()),
            b.budget,
        ));
    }
    out
}

// What the receipt said of one task: its id, its kind, and when it is due.
fn receipt(item: &Value, op: &str, result: Option<ToolOutcome<'_>>, index: usize) -> Vec<Row> {
    let Some((entry, id)) = receipt_of(result, index).and_then(|e| Some((e, e.opt_str("id")?)))
    else {
        return match result.and_then(|o| o.items.get(index)) {
            Some(one) if one.ok => Vec::new(),
            Some(one) => one
                .error
                .as_deref()
                .map(|err| body(err, Body::Err))
                .unwrap_or_default(),
            None => result
                .filter(|o| o.ok == Some(false))
                .map(|o| body(&o.failure_text(), Body::Err))
                .unwrap_or_default(),
        };
    };
    let mut runs = vec![
        Run::fixed(format!("→ {id}"), fixed::TOOL_PATH),
        Run::fixed(
            format!(" {}", item.opt_str("kind").unwrap_or("command")),
            fixed::MUTED,
        ),
    ];
    if op != "now"
        && let Some(stamp) = entry.opt_str("at")
    {
        runs.push(Run::fixed(format!(" {stamp}"), fixed::DIM));
    }
    if let Some(timeout) = item.opt_str("timeout").filter(|one| !one.is_empty()) {
        runs.push(Run::fixed(format!(" timeout {timeout}"), fixed::DIM));
    }
    vec![Row::line(runs)]
}

fn receipt_of<'a>(result: Option<ToolOutcome<'a>>, index: usize) -> Option<&'a Value> {
    result?
        .details_arr()
        .get(index)
        .filter(|one| !one.is_null())
}

fn status(result: Option<ToolOutcome<'_>>) -> String {
    let Some(details) = result.and_then(|o| o.details) else {
        return String::new();
    };
    let mut out = format!("{} => {}", details.str("id"), details.str("state"));
    for (key, suffix) in [
        ("exit", ""),
        ("duration", "s"),
        ("bytes", " bytes"),
        ("remaining", ""),
        ("skipped", ""),
    ] {
        if let Some(value) = details.i64(key).filter(|n| *n > 0) {
            out.push_str(&format!(", {key} {value}{suffix}"));
        }
    }
    if details.bool("truncated") {
        out.push_str(", truncated");
    }
    if let Some(next) = details.opt_str("next") {
        out.push_str(&format!(", next {next}"));
    }
    out
}

fn listing(result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let rows = result.map_or(&[][..], |o| o.details_arr());
    let total = rows.len();
    rows.iter()
        .enumerate()
        .map(|(at, row)| {
            let s = |key: &str| row.scalar(key).unwrap_or_default();
            let runs = vec![
                Run::plain(s("id")),
                tree::value(" "),
                tree::value(s("kind")),
                tree::value(" "),
                tree::value(s("state")),
                tree::value(format!(" {}B", s("bytes"))),
            ];
            tree::entry(at + 1 == total, runs)
        })
        .collect()
}
