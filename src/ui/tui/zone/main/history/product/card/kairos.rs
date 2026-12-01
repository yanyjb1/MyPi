// kairos: a card per started task, one line per inquiry.

use serde_json::Value;

use super::super::super::row::{Lead, Row, Run};
use super::super::super::spans::Spans;
use super::frame::frame as panel;
use super::tree;
use super::{
    Section, State, ToolBlock, ToolOutcome, ToolRenderer, arg_str, error_under, head, one_line,
    output_lines, partial, spans_of,
};
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::theme::fixed;

// The one-line forms; a starting call draws a card per task, and `result` takes the plain card.
pub(crate) fn inline(b: &ToolBlock<'_>) -> Option<Vec<Row>> {
    let op = arg_str(b.args, "type")?;
    if op == "result" {
        return None;
    }
    if starts(&op) {
        return Some(cards(b, &op));
    }
    let state = State::of(b.result);
    let label = |name: &str| head(state, name);
    let mut out = Vec::new();
    match op.as_str() {
        "list" => {
            out.push(Row::of(Lead::None, label("Kairos-Inquiry")));
            out.extend(listing(b.result));
            out.extend(error_under(b.result));
        }
        "status" => {
            let mut runs = label("Kairos-Inquiry");
            runs.push(Run::fixed(format!(": {}", status(b.result)), fixed::MUTED));
            out.push(Row::of(Lead::None, runs));
            out.extend(error_under(b.result));
        }
        _ => {
            let id = arg_str(b.args, "id").unwrap_or_default();
            let mut runs = label("Kairos-Rescind");
            runs.push(Run::fixed(format!(": {id} canceled"), fixed::MUTED));
            out.push(Row::of(Lead::None, runs));
            out.extend(error_under(b.result));
        }
    }
    Some(out)
}

pub(crate) struct Payload;

impl ToolRenderer for Payload {
    fn title(&self, b: &ToolBlock<'_>) -> Option<String> {
        (op(b.args) == "result")
            .then(|| format!("result of {}", arg_str(b.args, "id").unwrap_or_default()))
    }

    fn call_body(&self, _b: &ToolBlock<'_>) -> Vec<Row> {
        Vec::new()
    }

    fn result_sections(&self, _b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        vec![Section {
            label: None,
            lines: output_lines(o.text),
        }]
    }
}

// One card per task: the task's own command below the header, its receipt under a seam.
fn cards(b: &ToolBlock<'_>, op: &str) -> Vec<Row> {
    let tasks = partial::items(b.args, "tasks");
    if tasks.is_empty() {
        return vec![Row::of(Lead::None, head(State::of(b.result), "Kairos"))];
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
        let mut sections = vec![Section {
            label: None,
            lines: body(item, b.result, index, b.syntax),
        }];
        let tail = receipt(item, op, b.result, index);
        if !tail.is_empty() {
            sections.push(Section {
                label: None,
                lines: tail,
            });
        }
        out.extend(panel(
            Row::of(Lead::None, runs),
            state.edge(),
            state.bg(),
            sections,
            b.expanded,
            b.result.is_none_or(|o| o.ok.is_none()),
            b.budget,
            b.width,
        ));
    }
    out
}

// One task's content: a command in the shell's own colors, a wake text plain.
fn body(item: &Value, result: Option<ToolOutcome<'_>>, index: usize, syntax: &Syntax) -> Vec<Row> {
    let content = partial::field(item, "content").unwrap_or_default();
    if content.trim().is_empty() {
        return Vec::new();
    }
    let spans = match command(item) {
        true => spans_of(
            receipt_of(result, index).and_then(|one| one.get("memo")),
            syntax,
        ),
        false => Spans::default(),
    };
    content
        .lines()
        .enumerate()
        .map(|(at, line)| {
            let mut runs = Vec::new();
            if at == 0 && command(item) {
                runs.push(Run::fixed("$ ", fixed::DIM));
            }
            runs.extend(spans.paint(line, at + 1));
            Row::of(Lead::None, runs)
        })
        .collect()
}

// What the receipt said of one task: its id, its kind, and when it is due.
fn receipt(item: &Value, op: &str, result: Option<ToolOutcome<'_>>, index: usize) -> Vec<Row> {
    let Some(id) = id_of(result, index) else {
        return match result.and_then(|o| o.items.get(index)) {
            Some(one) if one.ok => Vec::new(),
            _ => error_under(result),
        };
    };
    let mut runs = vec![Run::fixed(format!("→ {id}"), fixed::TOOL_PATH)];
    runs.push(Run::fixed(
        format!(
            " {}",
            partial::field(item, "kind").unwrap_or_else(|| "command".into())
        ),
        fixed::MUTED,
    ));
    if op != "now"
        && let Some(stamp) = at(result, index)
    {
        runs.push(Run::fixed(format!(" {stamp}"), fixed::DIM));
    }
    if let Some(timeout) = partial::field(item, "timeout").filter(|one| !one.is_empty()) {
        runs.push(Run::fixed(format!(" timeout {timeout}"), fixed::DIM));
    }
    vec![Row::of(Lead::None, runs)]
}

// The operation a call named.
fn op(args: &str) -> String {
    arg_str(args, "type").unwrap_or_default()
}

// Whether an operation starts tasks rather than asking about them.
fn starts(op: &str) -> bool {
    matches!(op, "now" | "after" | "every")
}

// A task runs a shell command unless it says otherwise.
fn command(item: &Value) -> bool {
    partial::field(item, "kind").is_none_or(|kind| kind == "command")
}

// One task's receipt in the answer, when the answer carried one.
fn receipt_of<'a>(result: Option<ToolOutcome<'a>>, index: usize) -> Option<&'a Value> {
    result?
        .details?
        .as_array()?
        .get(index)
        .filter(|one| !one.is_null())
}

// The id a task's receipt named.
fn id_of(result: Option<ToolOutcome<'_>>, index: usize) -> Option<String> {
    Some(receipt_of(result, index)?.get("id")?.as_str()?.to_string())
}

fn at(result: Option<ToolOutcome<'_>>, index: usize) -> Option<String> {
    receipt_of(result, index)?
        .get("at")?
        .as_str()
        .map(str::to_string)
}

fn status(result: Option<ToolOutcome<'_>>) -> String {
    let Some(details) = result.and_then(|o| o.details) else {
        return String::new();
    };
    let text = |key: &str| details.get(key).and_then(Value::as_str).map(str::to_string);
    let number = |key: &str| details.get(key).and_then(Value::as_i64);
    let mut out = format!(
        "{} => {}",
        text("id").unwrap_or_default(),
        text("state").unwrap_or_default()
    );
    if let Some(exit) = number("exit") {
        out.push_str(&format!(", exit {exit}"));
    }
    if let Some(duration) = number("duration").filter(|n| *n > 0) {
        out.push_str(&format!(", {duration}s"));
    }
    if let Some(bytes) = number("bytes").filter(|n| *n > 0) {
        out.push_str(&format!(", {bytes} bytes"));
    }
    if details
        .get("truncated")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        out.push_str(", truncated");
    }
    if let Some(next) = text("next") {
        out.push_str(&format!(", next {next}"));
    }
    if let Some(remaining) = number("remaining") {
        out.push_str(&format!(", remaining {remaining}"));
    }
    if let Some(skipped) = number("skipped").filter(|n| *n > 0) {
        out.push_str(&format!(", skipped {skipped}"));
    }
    out
}

fn listing(result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let rows: Vec<Value> = result
        .and_then(|o| o.details)
        .and_then(|d| d.as_array().cloned())
        .unwrap_or_default();
    let total = rows.len();
    rows.iter()
        .enumerate()
        .map(|(at, row)| {
            let text = |key: &str| {
                row.get(key)
                    .map(|value| match value {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default()
            };
            let runs = vec![
                Run::plain(text("id")),
                tree::value(" "),
                tree::value(text("kind")),
                tree::value(" "),
                tree::value(text("state")),
                tree::value(format!(" {}B", text("bytes"))),
            ];
            tree::entry(at + 1 == total, runs)
        })
        .collect()
}
