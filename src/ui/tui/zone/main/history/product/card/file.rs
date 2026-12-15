// read, write and cd: the one-line forms, the numbered body, the preview.

use ratatui::style::Modifier;
use serde_json::Value;

use super::super::super::Val;
use super::super::super::row::{Ink, Row, Run};
use super::super::super::spans::Spans;
use super::frame::{GUTTER_MIN, expand_tabs, glyphs, markdown_numbered};
use super::{
    Args, State, ToolBlock, ToolOutcome, ToolRenderer, error_under, head, one_line, path_of,
    relativize,
};
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::theme::fixed;

pub(crate) struct FileTools;

impl ToolRenderer for FileTools {
    fn path(&self, b: &ToolBlock<'_>) -> Option<String> {
        path_of(b)
    }

    fn meta(&self, b: &ToolBlock<'_>) -> Vec<String> {
        b.args
            .text("content")
            .filter(|text| !text.is_empty())
            .map(|content| format!("{} lines", content.lines().count()))
            .into_iter()
            .collect()
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        write_preview(b)
    }
}

pub(crate) fn read_line(args: &Args<'_>, result: Option<ToolOutcome<'_>>, cwd: &str) -> Vec<Row> {
    let files = args.items("files");
    if files.is_empty() {
        let mut out = vec![Row::line(head(State::of(result), "Read"))];
        out.extend(error_under(result));
        return out;
    }
    files
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let mut runs = head(State::of_item(result, index), "Read:");
            let path = item.str("path");
            let mut named = relativize(cwd, path);
            match path.rfind(":!").map(|at| &path[at + 2..]) {
                Some("item") => {
                    let wanted = item.str("start");
                    if !wanted.trim().is_empty() {
                        named.push_str(&format!(" (item: {wanted})"));
                    }
                }
                None => {
                    if let Some(span) = read_range(item) {
                        named.push_str(&span);
                    }
                }
                Some(_) => {}
            }
            let ink = match read_failure(result, index) {
                Some(why) => {
                    named.push_str(&format!(" ({why})"));
                    fixed::ERR
                }
                None => fixed::TOOL_PATH,
            };
            runs.push(Run::fixed(format!(" {named}"), ink));
            Row::line(runs)
        })
        .collect()
}

// What one path's answer said went wrong, on the line of the path it names.
fn read_failure(result: Option<ToolOutcome<'_>>, index: usize) -> Option<String> {
    let error = result
        .and_then(|o| o.items.get(index))
        .filter(|item| !item.ok)
        .and_then(|item| item.error.as_deref())?;
    let text = one_line(error.trim());
    Some(match text.strip_prefix("file not found: ") {
        Some(_) => "file not found".to_string(),
        None => text,
    })
}

pub(crate) fn cd_line(args: &Args<'_>, result: Option<ToolOutcome<'_>>, cwd: &str) -> Vec<Row> {
    let state = State::of(result);
    let cwd_memo = result
        .and_then(|o| o.details)
        .filter(|d| d.opt_str("kind") == Some("cwd"));
    let want = cwd_memo
        .and_then(|d| d.opt_str("path").map(str::to_string))
        .or_else(|| args.text("path"));
    let base = cwd_memo.and_then(|d| d.opt_str("from")).unwrap_or(cwd);
    let mut runs = head(state, "Cd");
    if let Some(p) = want.filter(|p| !p.trim().is_empty()) {
        let ink = if state == State::Err {
            fixed::ERR
        } else {
            fixed::TOOL_PATH
        };
        runs.push(Run::fixed(format!(" {}", relativize(base, &p)), ink));
    }
    let mut out = vec![Row::line(runs)];
    out.extend(error_under(result));
    out
}

// The `:start-limit` beside an ordinary window read.
fn read_range(item: &Value) -> Option<String> {
    let begin = item.u64("start").or_else(|| {
        item.opt_str("start")
            .and_then(|text| text.trim().parse::<u64>().ok())
    });
    let limit = item.u64("limit");
    if begin.is_none() && limit.is_none() {
        return None;
    }
    let begin = begin.unwrap_or(1);
    Some(match limit {
        Some(n) => format!(":{}-{}", begin, begin + n.saturating_sub(1)),
        None => format!(":{begin}"),
    })
}

pub(crate) fn read_body(o: ToolOutcome<'_>, syntax: &Syntax) -> Vec<Row> {
    let table = Spans::by_path(o.details, syntax);
    let mut current: Option<&Spans> = None;
    let mut out: Vec<Row> = Vec::new();
    let mut numbered: Vec<(usize, String)> = Vec::new();
    for line in o.text.lines() {
        if let Some(path) = line.strip_prefix("==> ") {
            flush_numbered(&mut numbered, current, &mut out);
            current = Spans::for_path(&table, path.trim());
            out.push(Row::line(vec![Run::fixed(
                format!("==> {path}"),
                fixed::TOOL_PATH,
            )]));
            continue;
        }
        let parsed = line
            .trim_start()
            .split_once('\t')
            .and_then(|(n, text)| n.parse::<usize>().ok().map(|n| (n, text.to_string())));
        match parsed {
            Some((n, text)) => numbered.push((n, text)),
            None => {
                flush_numbered(&mut numbered, current, &mut out);
                out.push(Row::line(vec![Run::fixed(line, fixed::MUTED)]));
            }
        }
    }
    flush_numbered(&mut numbered, current, &mut out);
    out
}

// One numbered line: the number and its bar, the indentation's glyphs, then the text in its own colors.
fn numbered_row(n: usize, width: usize, text: &str, spans: Option<&Spans>) -> Row {
    let mut runs = vec![Run::fixed(format!("{n:>width$}│"), fixed::DIM)];
    let lead = text.len() - text.trim_start_matches([' ', '\t']).len();
    if lead > 0 {
        runs.push(Run::with(
            glyphs(&text[..lead]),
            Some(Ink::Fixed(fixed::DIM)),
            Modifier::DIM,
        ));
    }
    match spans {
        Some(spans) => runs.extend(after_lead(spans.paint(text, n), lead)),
        None => runs.push(Run::plain(expand_tabs(&text[lead..]))),
    }
    Row::line(runs)
}

fn flush_numbered(numbered: &mut Vec<(usize, String)>, spans: Option<&Spans>, out: &mut Vec<Row>) {
    if numbered.is_empty() {
        return;
    }
    let width = numbered
        .iter()
        .map(|(n, _)| n.to_string().len())
        .max()
        .unwrap_or(1)
        .max(GUTTER_MIN);
    for (n, text) in numbered.drain(..) {
        out.push(numbered_row(n, width, &text, spans));
    }
}

pub(crate) fn write_preview(b: &ToolBlock<'_>) -> Vec<Row> {
    let content = b.args.text("content").unwrap_or_default();
    if content.trim().is_empty() {
        return Vec::new();
    }
    let path = b.args.text("path").unwrap_or_default();
    if path.ends_with(".md") {
        return markdown_numbered(&content, b.inner_width());
    }
    let spans = b.spans();
    let lines: Vec<&str> = content.lines().collect();
    let width = lines.len().to_string().len().max(GUTTER_MIN);
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| numbered_row(i + 1, width, line, Some(&spans)))
        .collect()
}

// The runs left once the line's first `lead` bytes, drawn as indentation glyphs, have been dropped, with tabs expanded.
fn after_lead(runs: Vec<Run>, mut left: usize) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for mut run in runs {
        if left > 0 {
            let take = left.min(run.text.len());
            left -= take;
            if take == run.text.len() {
                continue;
            }
            run.text = run.text[take..].to_string();
        }
        run.text = expand_tabs(&run.text);
        out.push(run);
    }
    out
}
