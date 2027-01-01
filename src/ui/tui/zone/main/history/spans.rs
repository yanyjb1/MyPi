// A memo's color spans: the backend's per-line UTF-16 ranges, and the runs they paint.

use std::collections::BTreeMap;

use ratatui::style::Color;
use serde_json::Value;

use super::Val;
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::zone::main::history::row::Run;

// One memo's colored ranges, by 1-based line: half-open UTF-16 bounds and the ink color.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spans {
    lines: BTreeMap<usize, Vec<(usize, usize, Color)>>,
}

impl Spans {
    // A memo's spans; a missing or unreadable memo is an empty table.
    pub fn of(memo: Option<&str>, syntax: &Syntax) -> Spans {
        let parsed = memo.and_then(|memo| serde_json::from_str::<Value>(memo).ok());
        Spans::from_value(parsed.as_ref(), syntax)
    }

    // The spans under a value's `spans` key (or one nested level under `spans`); one bad entry is skipped.
    pub fn from_value(value: Option<&Value>, syntax: &Syntax) -> Spans {
        let mut spans = Spans::default();
        spans.merge_value(value, syntax);
        spans
    }

    // Merge additional `[line, from, to, ink]` entries into this table, returning the smallest line touched.
    pub fn merge_value(&mut self, value: Option<&Value>, syntax: &Syntax) -> Option<usize> {
        let mut first: Option<usize> = None;
        for (line, from, to, ink) in parse_raw_spans(value.and_then(|v| v.get("spans"))) {
            if let Some(color) = syntax.color(&ink) {
                self.lines.entry(line).or_default().push((from, to, color));
                first = Some(first.map_or(line, |prev| prev.min(line)));
            }
        }
        first
    }

    // A multi-file shape, one `path` per entry: the entries gathered under each path.
    pub fn by_path(value: Option<&Value>, syntax: &Syntax) -> Vec<(String, Spans)> {
        let mut out: Vec<(String, Spans)> = Vec::new();
        let items = value.and_then(|v| v.as_array().or_else(|| v.get("spans")?.as_array()));
        for item in items.into_iter().flatten() {
            let Some(path) = item.opt_str("path") else {
                continue;
            };
            let spans = Spans::from_value(Some(item), syntax);
            match out.iter_mut().find(|(name, _)| name == path) {
                Some((_, group)) => {
                    for (line, ranges) in spans.lines {
                        group.lines.entry(line).or_default().extend(ranges);
                    }
                }
                None => out.push((path.to_string(), spans)),
            }
        }
        out
    }

    // One line's runs: the spanned ranges painted, everything else plain.
    pub fn paint(&self, text: &str, line: usize) -> Vec<Run> {
        let Some(spans) = self.lines.get(&line) else {
            return vec![Run::plain(text)];
        };
        paint_line_ranges(text, spans)
            .into_iter()
            .map(|(piece, color)| match color {
                Some(color) => Run::fixed(piece, color),
                None => Run::plain(piece),
            })
            .collect()
    }
}

// Parse raw `[line, from, to, ink]` span arrays from a JSON value (direct or nested under `spans`).
pub(in crate::ui::tui::zone::main) fn parse_raw_spans(
    raw: Option<&Value>,
) -> Vec<(usize, usize, usize, String)> {
    let items = raw.and_then(|v| v.as_array().or_else(|| v.get("spans")?.as_array()));
    let mut out = Vec::new();
    for item in items.into_iter().flatten() {
        let Some([line, from, to, ink]) = item.as_array().map(Vec::as_slice) else {
            continue;
        };
        let (Some(line), Some(from), Some(to), Some(ink)) = (
            line.as_u64().and_then(|n| usize::try_from(n).ok()),
            from.as_u64().and_then(|n| usize::try_from(n).ok()),
            to.as_u64().and_then(|n| usize::try_from(n).ok()),
            ink.as_str(),
        ) else {
            continue;
        };
        out.push((line, from, to, ink.to_string()));
    }
    out
}

// Paint one line using half-open UTF-16 span ranges into merged `(text, color)` segments.
pub(in crate::ui::tui::zone::main) fn paint_line_ranges(
    text: &str,
    ranges: &[(usize, usize, Color)],
) -> Vec<(String, Option<Color>)> {
    if ranges.is_empty() {
        return vec![(text.to_string(), None)];
    }
    let mut spans = ranges.to_vec();
    spans.sort_by_key(|&(from, _, _)| from);
    let map = units(text);
    let end_of_line = text.len();
    let mut out: Vec<(String, Option<Color>)> = Vec::new();
    let mut at = 0usize;
    for (from, to, color) in spans {
        let start = byte(&map, from).min(end_of_line).max(at);
        let end = byte(&map, to).min(end_of_line);
        if end <= start {
            continue;
        }
        push_seg(&mut out, &text[at..start], None);
        push_seg(&mut out, &text[start..end], Some(color));
        at = end;
    }
    push_seg(&mut out, &text[at..], None);
    out
}

// Every UTF-16 unit of the line pointed at the byte its char starts at, the end included.
fn units(text: &str) -> Vec<usize> {
    let mut map = Vec::with_capacity(text.len() + 1);
    for (at, ch) in text.char_indices() {
        for _ in 0..ch.len_utf16() {
            map.push(at);
        }
    }
    map.push(text.len());
    map
}

// The byte a UTF-16 unit falls on; past the line is the line's end.
fn byte(map: &[usize], unit: usize) -> usize {
    map.get(unit).or_else(|| map.last()).copied().unwrap_or(0)
}

fn push_seg(out: &mut Vec<(String, Option<Color>)>, piece: &str, color: Option<Color>) {
    if piece.is_empty() {
        return;
    }
    if let Some((last_text, last_color)) = out.last_mut()
        && *last_color == color
    {
        last_text.push_str(piece);
        return;
    }
    out.push((piece.to_string(), color));
}
