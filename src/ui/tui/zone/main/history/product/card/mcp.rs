// mcp: a tree of servers and tools, and a card for one call.

use serde_json::Value;

use super::super::super::Val;
use super::super::super::row::{Row, Run};
use super::tree;
use super::{
    Args, Body, Section, State, ToolBlock, ToolOutcome, ToolRenderer, body, error_under,
    failed_section, head, item_error, loose,
};
use crate::ui::tui::theme::fixed;

// The one-line form; only `list` has one.
pub(crate) fn inline(args: &Args<'_>, result: Option<ToolOutcome<'_>>) -> Option<Vec<Row>> {
    if args.op() != "list" {
        return None;
    }
    let mut out = vec![Row::line(head(State::of(result), "MCP"))];
    out.extend(servers(result));
    out.extend(error_under(result));
    Some(out)
}

pub(crate) struct Call;

impl ToolRenderer for Call {
    fn title(&self, b: &ToolBlock<'_>) -> Option<String> {
        let items = b.args.items("calls");
        (items.len() == 1).then(|| target(&items[0]))
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        if b.result.is_some() {
            return Vec::new();
        }
        let calls = b.args.items("calls");
        if calls.len() <= 1 {
            return Vec::new();
        }
        calls
            .iter()
            .map(|item| {
                let mut runs = head(State::Pending, "MCP");
                runs.push(Run::fixed(format!(": {}", target(item)), fixed::MUTED));
                Row::line(runs)
            })
            .collect()
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        if o.items.len() <= 1 {
            if let Some(failed) = failed_section(&o) {
                return failed;
            }
            return Section::one(body(o.text, Body::Out));
        }
        let calls = b.args.items("calls");
        let bodies = bodies(o.text);
        let mut lines = Vec::new();
        for (index, item) in calls.iter().enumerate() {
            let mut runs = head(State::of_item(Some(o), index), "MCP");
            runs.push(Run::fixed(format!(": {}", target(item)), fixed::MUTED));
            lines.push(Row::line(runs));
            if o.items.get(index).is_some_and(|item| item.error.is_some()) {
                lines.extend(item_error(Some(o), index));
            } else if let Some(one) = bodies.get(index) {
                lines.extend(body(&one.join("\n"), Body::Out));
            }
        }
        Section::one(lines)
    }
}

// One call item as its row names it.
fn target(item: &Value) -> String {
    let arguments = match item.get("args") {
        Some(Value::Null) | None => "{}".to_string(),
        Some(other) => loose(other).to_string(),
    };
    format!(
        "call {} {} {arguments}",
        item.str("server"),
        item.str("tool")
    )
}

// The text's item bodies: an `==> ` line starts the next one.
fn bodies(text: &str) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("==> ") {
            out.push(Vec::new());
        } else if let Some(chunk) = out.last_mut() {
            chunk.push(line);
        } else {
            out.push(vec![line]);
        }
    }
    out
}

fn servers(result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let entries = result.map_or(&[][..], |o| o.details_arr());
    let total = entries.len();
    let mut out = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let last = at + 1 == total;
        out.push(tree::entry(last, vec![Run::plain(entry.str("server"))]));
        if let Some(error) = entry.opt_str("error") {
            out.push(tree::child(
                last,
                vec![Run::fixed(format!("(error: {error})"), fixed::ERR)],
            ));
            continue;
        }
        for tool in entry.arr("tools") {
            let mut runs = vec![
                Run::plain(tool.str("name")),
                tree::value(" : "),
                Run::plain(tool.str("description")),
            ];
            let required = tool
                .arr("required")
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            if !required.is_empty() {
                runs.push(tree::value(format!(" [required: {required}]")));
            }
            out.push(tree::child(last, runs));
        }
    }
    out
}
