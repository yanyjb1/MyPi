// search: the engine in the header, the words below it, one branch per hit.

use super::super::super::row::{Row, Run};
use super::frame::wrap_rows;
use super::tree;
use super::{Body, Section, ToolBlock, ToolOutcome, ToolRenderer, body, failed_section, one_line};
use crate::ui::tui::theme::fixed;

pub(crate) struct Search;

impl ToolRenderer for Search {
    fn label(&self, _b: &ToolBlock<'_>) -> Option<String> {
        Some("Search".to_string())
    }

    // The engine this call ran against, and how much it turned up.
    fn title(&self, b: &ToolBlock<'_>) -> Option<String> {
        let provider = b.args.text("provider").filter(|p| !p.trim().is_empty())?;
        let count = hits(b.result.map_or_default(|o| o.text)).len();
        Some(match count {
            0 => provider,
            n => format!("{provider} · {n} results"),
        })
    }

    // The words it searched for, on the header's second line.
    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        let Some(query) = b.args.text("query").filter(|q| !q.trim().is_empty()) else {
            return Vec::new();
        };
        let runs = vec![
            Run::fixed("Query: ", fixed::DIM),
            Run::fixed(one_line(&query), fixed::TOOL_TITLE),
        ];
        wrap_rows(vec![Row::line(runs)], b.inner_width())
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        if let Some(failed) = failed_section(&o) {
            return failed;
        }
        let list = hits(o.text);
        if list.is_empty() {
            return Section::one(body(o.text, Body::Out));
        }
        Section::one(wrap_rows(branches(list), b.inner_width()))
    }
}

// One branch per hit: the title, then its link or image metadata lines.
fn branches(hits: Vec<(String, Vec<(&'static str, String)>)>) -> Vec<Row> {
    let last = hits.len().saturating_sub(1);
    let mut rows = Vec::new();
    for (at, (title, details)) in hits.iter().enumerate() {
        let (head, note) = match title.split_once('|') {
            Some((head, note)) => (head.trim_end(), Some(note.trim())),
            None => (title.trim(), None),
        };
        let mut runs = vec![Run::fixed(head, fixed::TOOL_TITLE)];
        if let Some(note) = note {
            runs.push(Run::fixed(format!(" | {note}"), fixed::MUTED));
        }
        rows.push(tree::entry(at == last, runs));
        for (label, value) in details {
            let mut line = Vec::new();
            let ink = if *label == "source: " {
                fixed::DIM
            } else {
                fixed::TOOL_PATH
            };
            if !label.is_empty() {
                line.push(Run::fixed(*label, fixed::DIM));
            }
            line.push(Run::fixed(value, ink));
            rows.push(tree::child(at == last, line));
        }
    }
    rows
}

// A hit's title and link lines, in the text a text or image search prints.
fn hits(text: &str) -> Vec<(String, Vec<(&'static str, String)>)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(title) = numbered(line) else {
            continue;
        };
        let body: Vec<&str> = lines[at + 1..]
            .iter()
            .take_while(|next| numbered(next).is_none())
            .map(|next| next.trim())
            .collect();
        let mut details = Vec::new();
        for (prefix, label) in [
            ("image: ", "image: "),
            ("page: ", "page: "),
            ("source: ", "source: "),
        ] {
            if let Some(rest) = body.iter().find_map(|next| next.strip_prefix(prefix))
                && !rest.is_empty()
            {
                details.push((label, rest.to_string()));
            }
        }
        if details.is_empty()
            && let Some(url) = body.iter().find(|next| next.starts_with("http"))
        {
            details.push(("", (*url).to_string()));
        }
        out.push((title, details));
    }
    out
}

// The text of a `N. text` line; a line without a number answers nothing.
fn numbered(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    (digits > 0 && trimmed[digits..].starts_with(". ")).then(|| trimmed[digits + 2..].to_string())
}
