// memo: a written memo is a document, so it reads as markdown; the lists stay tables.

use super::super::super::Val;
use super::super::super::row::Row;
use super::super::table;
use super::frame::markdown_numbered;
use super::{Body, Section, ToolBlock, ToolOutcome, ToolRenderer, body, failed_section};

pub(crate) struct Memo;

impl ToolRenderer for Memo {
    fn title(&self, b: &ToolBlock<'_>) -> Option<String> {
        let op = b.args.op();
        let name = b.args.text("name").unwrap_or_default();
        let scope = b
            .args
            .text("scope")
            .unwrap_or_else(|| "current".to_string());
        Some(match op.as_str() {
            "show" | "history" => format!("{op} {name} {scope}"),
            "list" => format!("list {scope}"),
            _ => format!("{op} -> {name}"),
        })
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        if !matches!(b.args.op().as_str(), "add" | "mod") {
            return Vec::new();
        }
        b.args
            .text("content")
            .map(|content| markdown_numbered(&content, b.inner_width()))
            .unwrap_or_default()
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        if let Some(failed) = failed_section(&o) {
            return failed;
        }
        let op = b.args.op();
        let width = b.inner_width();
        let lines = match op.as_str() {
            "show" => match o.details.and_then(|d| d.opt_str("content")) {
                Some(content) => markdown_numbered(content, width),
                None => body(o.text, Body::Out),
            },
            "history" | "list" if o.details.is_some() => {
                let rows = o.details_arr();
                if op == "history" {
                    let cells = rows
                        .iter()
                        .map(|v| vec![v.str("ts").to_string(), v.str("content").to_string()])
                        .collect();
                    table::cells(vec!["time".into(), "content".into()], cells, width)
                } else {
                    let cells = rows
                        .iter()
                        .map(|name| vec![name.as_str().unwrap_or_default().to_string()])
                        .collect();
                    table::cells(vec!["name".into()], cells, width)
                }
            }
            "history" | "list" => body(o.text, Body::Out),
            _ => Vec::new(),
        };
        Section::one(lines)
    }
}
