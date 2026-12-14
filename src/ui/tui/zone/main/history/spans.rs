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
        let Some(value) = value else {
            return Spans::default();
        };
        let mut spans = Spans::default();
        let items = value
            .get("spans")
            .and_then(|v| v.as_array().or_else(|| v.get("spans")?.as_array()));
        for item in items.into_iter().flatten() {
            if let Some((line, from, to, ink)) = range_of(item, syntax) {
                spans.lines.entry(line).or_default().push((from, to, ink));
            }
        }
        spans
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

    pub fn for_path<'a>(table: &'a [(String, Spans)], path: &str) -> Option<&'a Spans> {
        table
            .iter()
            .find(|(held, _)| held.ends_with(path) || path.ends_with(held.as_str()))
            .map(|(_, spans)| spans)
    }

    // One line's runs: the spanned ranges painted, everything else plain.
    pub fn paint(&self, text: &str, line: usize) -> Vec<Run> {
        let Some(spans) = self.lines.get(&line) else {
            return vec![Run::plain(text)];
        };
        let mut spans = spans.clone();
        spans.sort_by_key(|&(from, _, _)| from);
        let map = units(text);
        let end_of_line = text.len();
        let mut out: Vec<Run> = Vec::new();
        let mut buf = String::new();
        let mut ink: Option<Color> = None;
        let mut at = 0usize;
        for (from, to, color) in spans {
            let start = byte(&map, from).min(end_of_line).max(at);
            let end = byte(&map, to).min(end_of_line);
            if end <= start {
                continue;
            }
            put(&mut out, &mut buf, &mut ink, None, &text[at..start]);
            put(&mut out, &mut buf, &mut ink, Some(color), &text[start..end]);
            at = end;
        }
        put(&mut out, &mut buf, &mut ink, None, &text[at..]);
        flush(&mut out, &mut buf, ink);
        out
    }
}

// One `[line, from, to, ink]` item, or nothing when any field is off.
fn range_of(item: &Value, syntax: &Syntax) -> Option<(usize, usize, usize, Color)> {
    let [line, from, to, ink] = item.as_array()?.as_slice() else {
        return None;
    };
    Some((
        usize::try_from(line.as_u64()?).ok()?,
        usize::try_from(from.as_u64()?).ok()?,
        usize::try_from(to.as_u64()?).ok()?,
        syntax.color(ink.as_str()?)?,
    ))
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
    match map.get(unit).or_else(|| map.last()) {
        Some(at) => *at,
        None => 0,
    }
}

// Add one piece of the line under one ink, merging it into a neighbor of the same ink.
fn put(
    out: &mut Vec<Run>,
    buf: &mut String,
    ink: &mut Option<Color>,
    color: Option<Color>,
    piece: &str,
) {
    if piece.is_empty() {
        return;
    }
    if *ink != color {
        flush(out, buf, *ink);
        *ink = color;
    }
    buf.push_str(piece);
}

// Turn the run being gathered into a `Run`, if it holds anything.
fn flush(out: &mut Vec<Run>, buf: &mut String, ink: Option<Color>) {
    if buf.is_empty() {
        return;
    }
    let text = std::mem::take(buf);
    out.push(match ink {
        Some(color) => Run::fixed(text, color),
        None => Run::plain(text),
    });
}
