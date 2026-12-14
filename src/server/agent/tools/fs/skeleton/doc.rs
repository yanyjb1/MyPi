// Document view and line-number projection over a masked source file.

use std::path::Path;

use serde_json::{Value, json};

use super::mask;
use crate::server::agent::tools::fs::lang::{self, Table};
use crate::server::agent::tools::fs::text;

// How wide a line-number gutter is for a file of `total` lines: its own last number's digits.
pub(crate) fn width(total: usize) -> usize {
    total.to_string().len()
}

// One source line behind its gutter: the number right-aligned, then the pipe, then the text. A blank number leaves the same width of spaces, so both kinds start in one column.
pub(crate) fn numbered(width: usize, mark: Option<usize>, line: &str) -> String {
    match mark {
        Some(at) => format!("{at:>width$}|{line}"),
        None => format!("{:>width$}|{line}", ""),
    }
}

// Append one line with optional gutter and line number. When gutter is on, blank lines emit a bare newline to save tokens; when gutter is off, lines stay verbatim.
pub(crate) fn push_line(
    out: &mut String,
    at: usize,
    line: &str,
    mark: bool,
    gutter: bool,
    width: usize,
) {
    if !gutter {
        out.push_str(line);
        out.push('\n');
        return;
    }
    if line.trim().is_empty() {
        out.push('\n');
        return;
    }
    out.push_str(&numbered(width, mark.then_some(at), line));
    out.push('\n');
}

// Filter a file's syntax stains to lines matching `keep` (1-based line numbers).
pub(crate) fn stains_where(
    path: &Path,
    text: &str,
    keep: impl Fn(usize) -> bool,
) -> Vec<lang::Stained> {
    lang::stains(path, text)
        .into_iter()
        .filter(|one| keep(one.line))
        .collect()
}

// Build `{ "path": ..., "spans": [...] }` for lines matching `keep` (1-based), returning `None` when empty.
pub(crate) fn stains_entry(path: &Path, text: &str, keep: impl Fn(usize) -> bool) -> Option<Value> {
    let spans = stains_where(path, text, keep);
    (!spans.is_empty())
        .then(|| json!({ "path": path.display().to_string(), "spans": lang::spans(&spans) }))
}

// One file prepared for projection: raw lines, masked lines, and gutter width computed once.
pub(crate) struct Doc<'a> {
    pub(crate) path: &'a Path,
    pub(crate) text: &'a str,
    pub(crate) raw: Vec<&'a str>,
    pub(crate) drawn: Vec<mask::Shown<'a>>,
    pub(crate) width: usize,
}

impl<'a> Doc<'a> {
    pub(crate) fn new(path: &'a Path, text: &'a str) -> Self {
        let raw: Vec<&str> = text.lines().collect();
        let width = width(raw.len());
        let drawn = mask::block(&raw);
        Self {
            path,
            text,
            raw,
            drawn,
            width,
        }
    }

    // Visible (non-skipped) masked text of 0-based line `at`.
    pub(crate) fn line(&self, at: usize) -> Option<&str> {
        match self.drawn.get(at) {
            Some(mask::Shown::Line(line)) => Some(line.as_ref()),
            _ => None,
        }
    }

    // Whether 0-based line `at` is drawn (not consumed by a folded base64 run).
    pub(crate) fn visible(&self, at: usize) -> bool {
        matches!(self.drawn.get(at), Some(mask::Shown::Line(_)))
    }

    // Extract 1-based `(line_no, masked_text)` for skeleton lines within 1-based inclusive `first..=last`.
    pub(crate) fn skeleton_run(
        base: &[String],
        table: &Table,
        first: usize,
        last: usize,
    ) -> Vec<(usize, String)> {
        let Some((first, last)) = text::clamp_range(base.len(), first, last) else {
            return Vec::new();
        };
        (first..=last)
            .filter(|at| table.in_skeleton(at - 1))
            .map(|at| (at, mask::line(base[at - 1].as_str()).into_owned()))
            .collect()
    }

    // Collect `{ "path": ..., "spans": [...] }` for 1-based lines matching `keep`.
    pub(crate) fn stains_entry(&self, keep: impl Fn(usize) -> bool) -> Option<Value> {
        stains_entry(self.path, self.text, keep)
    }
}
