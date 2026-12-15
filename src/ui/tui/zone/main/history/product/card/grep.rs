// grep: the query and its counts in the header, the answer's own sections below it.

use serde_json::Value;

use super::super::super::row::{Row, Run};
use super::super::super::spans::Spans;
use super::{Section, ToolBlock, ToolOutcome, ToolRenderer, failed_section, one_line};
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::theme::fixed;

// The gap between a row's columns and its text.
const GAP: &str = "  ";

pub(crate) struct Grep;

impl ToolRenderer for Grep {
    fn label(&self, _b: &ToolBlock<'_>) -> Option<String> {
        Some("Grep".to_string())
    }

    fn meta(&self, b: &ToolBlock<'_>) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(query) = b.args.text("query").filter(|q| !q.trim().is_empty()) {
            out.push(format!("{:?}", one_line(&query)));
        }
        if let Some(o) = b.result {
            out.extend(counts(o.text));
        }
        out
    }

    fn call_body(&self, _b: &ToolBlock<'_>) -> Vec<Row> {
        Vec::new()
    }

    // The head row's counts stand in for a line total.
    fn result_measure(&self, _o: ToolOutcome<'_>) -> Option<String> {
        None
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        if let Some(failed) = failed_section(&o) {
            return failed;
        }
        Section::one(rows(o.text, o.details, b.syntax))
    }
}

fn counts(text: &str) -> Vec<String> {
    let Some(stats) = text.lines().next().and_then(head_stats) else {
        return Vec::new();
    };
    stats
        .split(", ")
        .map(str::to_string)
        .filter(|field| field != "literal" && field != "regex")
        .take(4)
        .collect()
}

// What follows the query on the head row: the split is on the last `": "`, since the query may hold one.
fn head_stats(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("grep \"")?;
    rest.rsplit_once("\": ").map(|(_, stats)| stats)
}

// Every row of the answer but its head, each painted from the coordinates of the file it sits in.
fn rows(text: &str, details: Option<&Value>, syntax: &Syntax) -> Vec<Row> {
    let table = Spans::by_path(details, syntax);
    let mut current: Option<&Spans> = None;
    let mut next: Option<usize> = None;
    let mut head = true;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if head {
            head = false;
            if head_stats(line).is_some() {
                continue;
            }
        }
        if let Some(spans) = file_of(line, &table) {
            current = Some(spans);
            next = None;
        }
        let at = source_line(line, &mut next);
        out.push(row(line, current, at));
    }
    out
}

// The 1-based line of a source row: its own gutter number, or the line it follows when the gutter holds none.
fn source_line(line: &str, next: &mut Option<usize>) -> Option<usize> {
    let (head, _) = barred(line)?;
    let at = line_number(&head).or(*next)?;
    *next = Some(at + 1);
    Some(at)
}

// The file a block's own header names: a path the memo holds, spelled the way the answer spells it.
fn file_of<'a>(line: &str, table: &'a [(String, Spans)]) -> Option<&'a Spans> {
    let head = line.split(':').next()?;
    if head.starts_with(' ') || !head.contains('/') {
        return None;
    }
    table
        .iter()
        .find(|(held, _)| held.ends_with(head))
        .map(|(_, spans)| spans)
}

// One row, colored by what it holds.
fn row(line: &str, spans: Option<&Spans>, at: Option<usize>) -> Row {
    if let Some(rest) = line.trim_start().strip_prefix('[') {
        return notice(line, rest);
    }
    if line.starts_with("DOWNSHIFTED") {
        return Row::line(vec![Run::fixed(line, fixed::WARN)]);
    }
    if line.starts_with("==> ") || is_file_header(line) {
        return Row::line(vec![Run::fixed(line, fixed::TOOL_PATH)]);
    }
    if line.trim_start().starts_with("in: ") {
        return Row::line(vec![Run::fixed(line, fixed::DIM)]);
    }
    if let Some((head, body)) = barred(line) {
        return columns(Run::fixed(head, fixed::DIM), body, spans.zip(at));
    }
    if let Some((head, body)) = spaced(line) {
        let ink = if names_file(head) {
            fixed::TOOL_PATH
        } else {
            fixed::DIM
        };
        return columns(Run::fixed(head, ink), body, None);
    }
    Row::line(vec![Run::plain(line)])
}

// A bracketed row: a section's own title, a scope warning, or what a cap left out.
fn notice(line: &str, rest: &str) -> Row {
    let titled = ["[type] ", "[module] ", "[x-ray] ", "[hits] "]
        .iter()
        .any(|title| line.starts_with(title));
    if titled {
        return Row::line(vec![Run::fixed(line, fixed::TOOL_TITLE).bold()]);
    }
    let capped = rest.starts_with("scope]")
        || rest.starts_with("downshifted ")
        || line.starts_with("[+")
        || line.starts_with("DOWNSHIFTED");
    Row::line(vec![Run::fixed(
        line,
        if capped { fixed::WARN } else { fixed::DIM },
    )])
}

// A source row: the gutter of line numbers before its bar, and the line itself after it.
fn barred(line: &str) -> Option<(String, &str)> {
    let (head, tail) = line.split_at(line.find('|')?);
    if !head
        .chars()
        .all(|c| c == ' ' || c == '.' || c.is_ascii_digit())
    {
        return None;
    }
    let body = tail.get(1..)?;
    if head.trim().is_empty() {
        return Some((head.to_string(), body));
    }
    match head.strip_suffix(' ') {
        Some(trimmed) => Some((trimmed.to_string(), body.strip_prefix(' ').unwrap_or(body))),
        None => Some((head.to_string(), body)),
    }
}

// A file header line: `path` or `path:line` at column 0, with a file extension.
fn is_file_header(line: &str) -> bool {
    if line.starts_with([' ', '\t']) || line.contains(' ') {
        return false;
    }
    match line.rsplit_once(':') {
        Some((path, num)) => {
            !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) && names_file(path)
        }
        None => names_file(line),
    }
}

// Whether a column names a file: its last segment carries an extension.
fn names_file(head: &str) -> bool {
    let name = head.rsplit(['/', '\\']).next().unwrap_or(head);
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty())
}

// The file line a hit row's gutter names, taken from the last run of digits it holds.
fn line_number(head: &str) -> Option<usize> {
    head.rsplit(|ch: char| !ch.is_ascii_digit())
        .next()
        .filter(|digits| !digits.is_empty())?
        .parse()
        .ok()
}

// An indented row in two columns: a path and its signature, a span and its signature, a file and its count.
fn spaced(line: &str) -> Option<(&str, &str)> {
    let indent = line.len() - line.trim_start().len();
    if indent == 0 {
        return None;
    }
    let (head, _) = line[indent..].split_once(GAP)?;
    let span = head.chars().all(|c| c == '.' || c.is_ascii_digit());
    if !span && !names_file(head) {
        return None;
    }
    let end = indent + head.len();
    Some((&line[..end], line[end..].trim_start_matches(' ')))
}

// The columns before a row's text, then the text in its own colors.
fn columns(head: Run, body: &str, at: Option<(&Spans, usize)>) -> Row {
    if body.is_empty() {
        return Row::line(vec![head]);
    }
    let mut runs = vec![head, Run::fixed(GAP, fixed::DIM)];
    match at {
        Some((spans, line)) => runs.extend(spans.paint(body, line)),
        None => runs.push(Run::plain(body)),
    }
    Row::line(runs)
}
