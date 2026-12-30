// browser: one line per operation, except `eval`, whose script is its own body.

use super::super::super::row::{Row, Run};
use super::frame::wrap_rows;
use super::{
    Args, Body, Section, State, ToolBlock, ToolOutcome, ToolRenderer, body, command_rows,
    failed_section, head, non_empty_lines, one_line, short_url, truncate,
};
use crate::ui::tui::text::glyphs as g;
use crate::ui::tui::theme::fixed;

// The one-line form every operation but `eval` takes.
pub(crate) fn inline(args: &Args<'_>, result: Option<ToolOutcome<'_>>) -> Option<Vec<Row>> {
    let op = args.op();
    if op == "eval" {
        return None;
    }
    let mut runs = head(State::of(result), &label_of(&op));
    let mut meta: Vec<String> = Vec::new();
    let mut values: Vec<String> = Vec::new();
    let named = |key: &str| args.text(key).filter(|text| !text.trim().is_empty());
    match op.as_str() {
        "read" => {
            values.push(match named("target") {
                Some(t) if t.trim().eq_ignore_ascii_case("operable") => {
                    "operable controls".to_string()
                }
                Some(u) => short_url(&u),
                None => "page".to_string(),
            });
            if args.text("value").is_some_and(|v| {
                let v = v.trim();
                v.eq_ignore_ascii_case("dom") || v.eq_ignore_ascii_case("raw")
            }) {
                meta.push("raw".to_string());
            }
            if let Some(o) = result.filter(|o| o.ok == Some(true)) {
                meta.push(format!("{} lines", non_empty_lines(o.text)));
            }
        }
        "open" => values.extend(named("target").map(|u| short_url(&u))),
        "click" | "double_click" | "fill" | "select" => {
            values.extend(named("target").map(|s| truncate(&one_line(&s), 48)));
        }
        "drag" => {
            let end = |key: &str| named(key).map(|s| truncate(&one_line(&s), 32));
            match (end("target"), end("value")) {
                (Some(from), Some(to)) => values.push(format!("{from} -> {to}")),
                (from, to) => values.extend(from.or(to)),
            }
        }
        "scroll" => values.push(format!(
            "{}px",
            args.scalar("value").unwrap_or_else(|| "600".to_string())
        )),
        "screenshot" => {
            match named("target") {
                Some(sel) => values.push(truncate(&one_line(&sel), 48)),
                None => meta.push("full page".to_string()),
            }
            if let Some(o) = result.filter(|o| o.ok == Some(true))
                && let Some(path) = o.text.split(" -> ").nth(1)
            {
                values.push(truncate(&one_line(path), 60));
            }
        }
        other if !other.is_empty() => values.push(other.to_string()),
        _ => {}
    }
    if !values.is_empty() {
        runs.push(Run::fixed(format!(" {}", values.join(" ")), fixed::MUTED));
    }
    for m in meta {
        runs.push(Run::fixed(format!(" {} {m}", g::SEP), fixed::DIM));
    }
    let mut out = vec![Row::line(runs)];
    out.extend(super::error_under(result));
    Some(out)
}

// `eval` alone opens a card: the script in the body, its answer below.
pub(crate) struct Browser;

impl ToolRenderer for Browser {
    fn label(&self, b: &ToolBlock<'_>) -> Option<String> {
        if b.args.op() != "eval" {
            return None;
        }
        let main = b
            .args
            .text("target")
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("main"));
        Some(if main {
            "Browser Eval (main)".to_string()
        } else {
            "Browser Eval".to_string()
        })
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        b.args
            .text("value")
            .map(|script| wrap_rows(command_rows(&script, &b.spans(), false), b.inner_width()))
            .unwrap_or_default()
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        if let Some(failed) = failed_section(&o) {
            return failed;
        }
        match b.args.op().as_str() {
            "eval" => Section::one(body(o.text, Body::Out)),
            _ => Vec::new(),
        }
    }
}

fn label_of(op: &str) -> String {
    let mut chars = op.chars();
    match chars.next() {
        Some(c) => format!("Browser {}{}", c.to_uppercase(), chars.as_str()),
        None => "Browser".to_string(),
    }
}
