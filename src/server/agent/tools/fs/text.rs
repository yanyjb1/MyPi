// Pure text primitives: line endings (EOL), line splitting, 1-based range clamping/formatting, and single-change context.

use std::borrow::Cow;
use std::path::Path;

use serde_json::{Value, json};

use super::item;
use super::lang::{self, Table};
use super::skeleton::{self, mask};

// Lines a window keeps above and below a change when no enclosing item frames it.
const WINDOW: usize = 5;

// What a file's lines end in. A file that carries any CRLF is written back as all CRLF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Eol {
    Lf,
    Crlf,
}

impl Eol {
    // The ending this text is written with.
    pub(crate) fn of(text: &str) -> Self {
        if text.contains("\r\n") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }

    // The text with every line ending read as a plain newline: what the tools edit and the languages parse.
    pub(crate) fn plain(self, text: &str) -> Cow<'_, str> {
        if !text.contains('\r') {
            return Cow::Borrowed(text);
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('\r') {
            out.push_str(&rest[..at]);
            out.push('\n');
            rest = rest[at + 1..].strip_prefix('\n').unwrap_or(&rest[at + 1..]);
        }
        out.push_str(rest);
        Cow::Owned(out)
    }

    // The text with every line ending written as this one. A text already in another ending is read as plain first.
    pub(crate) fn write(self, text: &str) -> String {
        let plain = self.plain(text);
        match self {
            Self::Lf => plain.into_owned(),
            Self::Crlf => {
                let mut out = String::with_capacity(plain.len() + plain.len() / 16);
                for (at, line) in plain.split('\n').enumerate() {
                    if at > 0 {
                        out.push_str("\r\n");
                    }
                    out.push_str(line);
                }
                out
            }
        }
    }
}

// Which line (1-based) a byte position sits on.
pub(crate) fn line_of(text: &str, pos: usize) -> usize {
    text[..pos.min(text.len())].matches('\n').count() + 1
}

// A text's lines, with no empty line for the newline that ends it.
pub(crate) fn lines_of(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    lines
}

// `first-last`, or the single line number when both are equal.
pub(crate) fn span(first: usize, last: usize) -> String {
    if last > first {
        format!("{first}-{last}")
    } else {
        first.to_string()
    }
}

// Clamp a 1-based inclusive range against a file of `len` lines; `None` when empty or inverted.
pub(crate) fn clamp_range(len: usize, first: usize, last: usize) -> Option<(usize, usize)> {
    if len == 0 || last < first {
        return None;
    }
    let first = first.clamp(1, len);
    let last = last.min(len);
    (first <= last).then_some((first, last))
}

// The owned lines of a 1-based inclusive range.
pub(crate) fn take_lines(lines: &[&str], first: usize, last: usize) -> Vec<String> {
    let Some((first, last)) = clamp_range(lines.len(), first, last) else {
        return Vec::new();
    };
    lines[first - 1..last]
        .iter()
        .map(|line| (*line).to_string())
        .collect()
}

// The one-line receipt for `edit` / `final`: lines removed, lines inserted, net shift, new total.
pub(crate) fn receipt(from: usize, old_lines: usize, new_lines: usize, total: usize) -> String {
    let to = from + old_lines.saturating_sub(1);
    let below = new_lines as i64 - old_lines as i64;
    format!(
        "replaced lines {from}-{to} ({old_lines}) with {new_lines} lines; below {below:+}; \
         file now {total} lines"
    )
}

// The context of one change: `{"excerpt": {"from": n, "lines": [...], "gap": [...], "spans": [...]}}`.
pub(crate) fn context(table: &Table, text: &str, at: usize, span: usize, path: &Path) -> Value {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return json!({ "excerpt": { "from": 1, "lines": [], "gap": [], "spans": [] } });
    }
    let at = at.clamp(1, lines.len());
    let end = (at + span.max(1) - 1).min(lines.len());
    let (from, to) = match item::innermost(table, at - 1) {
        // The item stands in only for a change below its own first line; one on that line draws the window.
        Some(found) if found.open < at && found.last() >= end => (found.open, found.close),
        _ => (
            at.saturating_sub(WINDOW).max(1) - 1,
            (end + WINDOW).min(lines.len()) - 1,
        ),
    };

    let drawn = mask::block(&lines);
    let (from, to) = mask::around(&drawn, from, at - 1, to).unwrap_or((from, from));
    let mut shown: Vec<String> = Vec::new();
    let mut stand: Vec<usize> = Vec::new();
    for (offset, held) in drawn[from..=to].iter().enumerate() {
        if let mask::Shown::Line(line) = held {
            shown.push(line.to_string());
            stand.push(from + offset + 1);
        }
    }
    let stained = skeleton::stains_where(path, text, |line| stand.contains(&line));
    json!({ "excerpt": { "from": from + 1, "lines": shown, "gap": stand, "spans": lang::spans(&stained) } })
}
