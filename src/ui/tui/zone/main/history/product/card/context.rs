// context: the call history as one table per operation.

use serde_json::Value;

use super::super::super::Val;
use super::super::super::row::Row;
use super::super::table;
use super::{Args, Body, Section, ToolBlock, ToolOutcome, ToolRenderer, body, failed_section};

pub(crate) struct Context;

impl ToolRenderer for Context {
    fn title(&self, b: &ToolBlock<'_>) -> Option<String> {
        let op = b.args.op();
        Some(match op.as_str() {
            "show" => format!("show the content of {}", listing(b.args, "ids")),
            _ => format!(
                "query {} in the scope of {}, top {}, {}",
                listing(b.args, "anchor"),
                b.args.scalar("tool").unwrap_or_else(|| "shell".to_string()),
                b.args.scalar("limit").unwrap_or_else(|| "3".to_string()),
                b.args
                    .scalar("direction")
                    .unwrap_or_else(|| "after".to_string()),
            ),
        })
    }

    fn call_body(&self, _b: &ToolBlock<'_>) -> Vec<Row> {
        Vec::new()
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        if let Some(failed) = failed_section(&o) {
            return failed;
        }
        let lines = match o.details.and_then(Value::as_array) {
            Some(rows) => table_of(b, rows),
            None => body(o.text, Body::Out),
        };
        Section::one(lines)
    }
}

fn table_of(b: &ToolBlock<'_>, rows: &[Value]) -> Vec<Row> {
    let show = b.args.op() == "show";
    let (header, body_rows): (Vec<&str>, Vec<Vec<String>>) = if show {
        (
            vec!["id", "request", "result"],
            rows.iter()
                .map(|row| {
                    vec![
                        listing_of(row.get("id")),
                        cell_of(row.get("request")),
                        cell_of(row.get("result")),
                    ]
                })
                .collect(),
        )
    } else {
        (
            vec!["block", "tool", "status", "summary"],
            rows.iter()
                .map(|row| {
                    vec![
                        listing_of(row.get("id")),
                        listing_of(row.get("tool")),
                        if row.bool("ok") { "ok" } else { "failed" }.to_string(),
                        listing_of(row.get("summary")),
                    ]
                })
                .collect(),
        )
    };
    table::cells(
        header.into_iter().map(str::to_string).collect(),
        body_rows,
        b.inner_width(),
    )
}

// One argument as it reads in a title: strings bare, arrays joined.
fn listing(args: &Args<'_>, key: &str) -> String {
    args.value()
        .map_or_else(String::new, |value| listing_of(value.get(key)))
}

fn listing_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| listing_of(Some(item)))
            .collect::<Vec<_>>()
            .join(", "),
        Some(other) => other.as_scalar().unwrap_or_else(|| other.to_string()),
        None => String::new(),
    }
}

fn cell_of(value: Option<&Value>) -> String {
    value
        .and_then(Val::as_scalar)
        .unwrap_or_else(|| "(none)".to_string())
}
