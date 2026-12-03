// read, write and cd: the one-line forms, the numbered body, the preview.

use ratatui::style::Modifier;
use serde_json::Value;

use super::super::super::row::{Ink, Lead, Row, Run};
use super::super::super::spans::Spans;
use super::frame::{
    GUTTER_MIN, expand_tabs, file_spans, glyphs, markdown_numbered, spans_by_path, spans_of,
};
use super::{
    State, ToolBlock, ToolOutcome, ToolRenderer, arg_str, head, one_line, partial, path_of,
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
        let mut out = Vec::new();
        if let Some(content) = partial::text(b.args, "content")
            && !content.is_empty()
        {
            out.push(format!("{} lines", content.lines().count()));
        }
        out
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        write_preview(b)
    }
}

pub(crate) fn read_line(args: &str, result: Option<ToolOutcome<'_>>, cwd: &str) -> Vec<Row> {
    let files = partial::items(args, "files");
    let mut out = Vec::new();
    if files.is_empty() {
        out.push(Row::of(Lead::None, head(State::of(result), "Read")));
        return out;
    }
    for (index, item) in files.iter().enumerate() {
        let mut runs = head(State::of_item(result, index), "Read:");
        let path = partial::field(item, "path").unwrap_or_default();
        let mut named = relativize(cwd, &path);
        // A suffix picks the mode: `:!item` shows its block header from `start`, an unsuffixed path shows a line range, and no other mode shows either.
        match path.rfind(":!").map(|at| &path[at + 2..]) {
            Some("item") => {
                let wanted = partial::field(item, "start").unwrap_or_default();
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
        out.push(Row::of(Lead::None, runs));
    }
    out
}

// What one path's answer said went wrong, on the line of the path it names.
fn read_failure(result: Option<ToolOutcome<'_>>, index: usize) -> Option<String> {
    let error = result
        .and_then(|o| o.items.get(index))
        .filter(|item| !item.ok)
        .and_then(|item| item.error.as_deref())?;
    // The line already names the path, so a path that is nowhere says only that.
    let text = one_line(error.trim());
    Some(match text.strip_prefix("file not found: ") {
        Some(_) => "file not found".to_string(),
        None => text,
    })
}

pub(crate) fn cd_line(args: &str, result: Option<ToolOutcome<'_>>, cwd: &str) -> Vec<Row> {
    let state = State::of(result);
    let landed = result
        .and_then(|o| o.details)
        .filter(|d| d.get("kind").and_then(|k| k.as_str()) == Some("cwd"))
        .and_then(|d| d.get("path").and_then(|p| p.as_str()).map(String::from));
    let want = landed.or_else(|| arg_str(args, "path"));
    let base = result
        .and_then(|o| o.details)
        .and_then(|d| d.get("from").and_then(|p| p.as_str()).map(String::from))
        .unwrap_or_else(|| cwd.to_string());
    let mut runs = vec![
        Run::with(state.glyph(), Some(state.glyph_ink()), Modifier::empty()),
        Run::fixed(" Cd", fixed::TOOL_TITLE).bold(),
    ];
    if let Some(p) = want.filter(|p| !p.trim().is_empty()) {
        let ink = match state {
            State::Err => Ink::Fixed(fixed::ERR),
            _ => Ink::Fixed(fixed::TOOL_PATH),
        };
        runs.push(Run::with(
            format!(" {}", relativize(&base, &p)),
            Some(ink),
            Modifier::empty(),
        ));
    }
    vec![Row::of(Lead::None, runs)]
}

// The `:start-limit` beside an ordinary window read. `start` is the window's first line, sent as text; a value that is not a line number draws no range.
fn read_range(item: &Value) -> Option<String> {
    let begin = item
        .get("start")
        .and_then(|o| o.as_str())
        .and_then(|text| text.trim().parse::<u64>().ok());
    let limit = item.get("limit").and_then(|l| l.as_u64());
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
    let table = spans_by_path(o.details, syntax);
    let mut current: Option<&Spans> = None;
    let mut out: Vec<Row> = Vec::new();
    let mut numbered: Vec<(usize, String)> = Vec::new();
    for line in o.text.lines() {
        if let Some(path) = line.strip_prefix("==> ") {
            flush_numbered(&mut numbered, current, &mut out);
            current = file_spans(&table, path.trim());
            out.push(Row::of(
                Lead::None,
                vec![Run::fixed(format!("==> {path}"), fixed::TOOL_PATH)],
            ));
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
                out.push(Row::of(Lead::None, vec![Run::fixed(line, fixed::MUTED)]));
            }
        }
    }
    flush_numbered(&mut numbered, current, &mut out);
    out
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
        let mut runs = vec![Run::fixed(format!("{n:>width$}│"), fixed::DIM)];
        match spans {
            Some(spans) => {
                let lead = text.len() - text.trim_start_matches([' ', '\t']).len();
                if lead > 0 {
                    let head = glyphs(&text[..lead]);
                    runs.push(Run::with(head, Some(Ink::Fixed(fixed::DIM)), Modifier::DIM));
                }
                runs.extend(after_lead(spans.paint(&text, n), lead));
            }
            None => runs.push(Run::plain(expand_tabs(&text))),
        }
        out.push(Row::of(Lead::None, runs));
    }
}

// How a written file's content is drawn, decided by the suffix the path carries.
enum Body {
    // A document: the conversation's own markdown rendering, numbered by source line.
    Markdown,

    // Source: colored line by line, never wrapped.
    Code,
}

fn body_of(path: &str) -> Body {
    match path.ends_with(".md") {
        true => Body::Markdown,
        false => Body::Code,
    }
}

pub(crate) fn write_preview(b: &ToolBlock<'_>) -> Vec<Row> {
    let content = partial::text(b.args, "content").unwrap_or_default();
    if content.trim().is_empty() {
        return Vec::new();
    }
    let path = partial::text(b.args, "path").unwrap_or_default();
    match body_of(&path) {
        Body::Markdown => markdown_numbered(&content, b.inner_width()),
        Body::Code => code_preview(
            &content,
            &spans_of(b.result.and_then(|o| o.details), b.syntax),
        ),
    }
}

// Source: colored line by line, its own width the reader's business.
fn code_preview(content: &str, spans: &Spans) -> Vec<Row> {
    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();
    let gutter = total.to_string().len().max(GUTTER_MIN);
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let mut runs = vec![Run::fixed(format!("{:>gutter$} ", i + 1), fixed::DIM)];
        let lead = line.len() - line.trim_start_matches([' ', '\t']).len();
        if lead > 0 {
            let head = glyphs(&line[..lead]);
            runs.push(Run::with(head, Some(Ink::Fixed(fixed::DIM)), Modifier::DIM));
        }
        runs.extend(after_lead(spans.paint(line, i + 1), lead));
        out.push(Row::of(Lead::None, runs));
    }
    out
}

// The runs left once the line's first `lead` bytes, drawn as indentation glyphs, have been dropped.
fn after_lead(runs: Vec<Run>, lead: usize) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut left = lead;
    for mut run in runs {
        if left > 0 {
            let take = left.min(run.text.len());
            left -= take;
            if take == run.text.len() {
                continue;
            }
            run.text = run.text[take..].to_string();
        }
        out.push(run);
    }
    tabwise(out)
}

// A tab takes three columns, and the coordinates cut the line before it widens.
fn tabwise(runs: Vec<Run>) -> Vec<Run> {
    runs.into_iter()
        .map(|mut run| {
            run.text = expand_tabs(&run.text);
            run
        })
        .collect()
}
