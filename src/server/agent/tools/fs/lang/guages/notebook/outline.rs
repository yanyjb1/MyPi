// The notebook scan: which lines each cell of a `.ipynb` occupies, read as text and never parsed whole.
// The notebook sorter: one piece per cell, and nothing else numbered.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// What one cell of a notebook is, as its own brackets read.
pub(crate) struct Cell {
    // The cell's place in the `cells` array, 1-based, as ruff numbers it.
    pub(crate) index: usize,

    // Its own word: `code`, `markdown` or `raw`.
    pub(crate) kind: String,

    // The line its `{` opens on, 1-based.
    pub(crate) open: usize,

    // The line its `}` closes on, 1-based.
    pub(crate) close: usize,

    // The file line each row of its `source` stands on, 1-based and in row order; empty when the cell writes no source. One row is not one line: a source written as one string carries many rows on the line it stands on.
    pub(crate) rows: Vec<usize>,
}

// Every cell of one notebook, in the order the file writes them.
pub(crate) fn cells(text: &str) -> Vec<Cell> {
    let lines: Vec<&str> = text.lines().collect();
    let Some((open, close)) = cells_array(&lines) else {
        return Vec::new();
    };
    let mut out: Vec<Cell> = Vec::new();
    let mut at = open;
    while at <= close {
        let Some(start) = opening(&lines, at, close) else {
            break;
        };
        let Some(scan) = scan_cell(&lines, start, close) else {
            break;
        };
        out.push(Cell {
            index: out.len() + 1,
            kind: scan.kind,
            open: start + 1,
            close: scan.end + 1,
            rows: scan.rows,
        });
        at = scan.end + 1;
    }
    out
}

// What one pass over a cell read: the line it closes on, the word it is, and the file line each source row stands on.
struct CellScan {
    end: usize,
    kind: String,
    rows: Vec<usize>,
}

// One walk over a cell's rows: the brace count finds the close, and the same walk reads `cell_type` and the `source` array as it passes them.
fn scan_cell(lines: &[&str], start: usize, close: usize) -> Option<CellScan> {
    let last = close.min(lines.len().saturating_sub(1));
    let mut depth = 0isize;
    let mut quoted = false;
    let mut escaped = false;
    let mut end: Option<usize> = None;
    let mut kind: Option<String> = None;
    let mut src_seen = false;
    let mut src_track = false;
    let mut src_depth = 0isize;
    let mut src_quoted = false;
    let mut src_escaped = false;
    let mut src_open = 0usize;
    let mut src_done = false;
    let mut src_rows: Vec<usize> = Vec::new();
    for (at, line) in lines.iter().enumerate().take(last + 1).skip(start) {
        let text = *line;
        let at_top = depth == 1 || at == start;
        if !src_seen && at_top {
            if let Some(found) = key(text, "source") {
                src_seen = true;
                src_open = at;
                if let Some((_, value)) = text[found + "\"source\"".len()..].split_once(':') {
                    let value = value.trim_start();
                    if !value.starts_with('[') {
                        if value.starts_with('"') {
                            src_rows = vec![at + 1; rows_of(value)];
                        }
                    } else {
                        src_track = true;
                        if let Some(first) = value.strip_prefix('[').map(str::trim_start)
                            && first.starts_with('"')
                        {
                            src_rows.extend(std::iter::repeat_n(at + 1, rows_of(first)));
                        }
                    }
                }
            }
        }
        if src_track && !src_done && at > src_open {
            let element = text.trim_start();
            if element.starts_with('"') {
                src_rows.extend(std::iter::repeat_n(at + 1, rows_of(element)));
            }
        }
        for byte in text.bytes() {
            if escaped {
                escaped = false;
            } else if quoted {
                match byte {
                    b'\\' => escaped = true,
                    b'"' => quoted = false,
                    _ => {}
                }
            } else {
                match byte {
                    b'"' => quoted = true,
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 && end.is_none() {
                            end = Some(at);
                        }
                    }
                    _ => {}
                }
            }
            if src_track && !src_done {
                if src_escaped {
                    src_escaped = false;
                } else if src_quoted {
                    match byte {
                        b'\\' => src_escaped = true,
                        b'"' => src_quoted = false,
                        _ => {}
                    }
                } else {
                    match byte {
                        b'"' => src_quoted = true,
                        b'[' => src_depth += 1,
                        b']' => {
                            src_depth -= 1;
                            if src_depth == 0 {
                                src_done = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if kind.is_none()
            && at_top
            && let Some(word) = cell_type(text)
        {
            kind = Some(word);
        }
        if let Some(close_at) = end {
            return Some(CellScan {
                end: close_at,
                kind: kind.unwrap_or_else(|| "raw".to_string()),
                rows: src_rows,
            });
        }
    }
    None
}

// The word a cell writes as its `cell_type`, when its line carries one.
fn cell_type(line: &str) -> Option<String> {
    let at = key(line, "cell_type")?;
    let (_, value) = line[at + "\"cell_type\"".len()..].split_once(':')?;
    let word: String = value
        .trim()
        .trim_start_matches('"')
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    (!word.is_empty()).then_some(word)
}

// The `cells` array, 0-based: the line its first cell stands on, and the line its `]` closes on.
fn cells_array(lines: &[&str]) -> Option<(usize, usize)> {
    let named = lines.iter().position(|line| key(line, "cells").is_some())?;
    let open = (named..lines.len()).find(|at| lines[*at].contains('['))?;
    let close = matching(lines, open, b'[', lines.len())?;
    Some((open + 1, close))
}

// The first line at or below `from` that opens an object.
fn opening(lines: &[&str], from: usize, end: usize) -> Option<usize> {
    (from..=end.min(lines.len().saturating_sub(1))).find(|at| lines[*at].contains('{'))
}

// The line the bracket opened on `open` finally closes on, counting brackets and stepping over quoted text.
fn matching(lines: &[&str], open: usize, opener: u8, end: usize) -> Option<usize> {
    let closer = if opener == b'[' { b']' } else { b'}' };
    let mut depth = 0isize;
    let mut quoted = false;
    let mut escaped = false;
    let last = end.min(lines.len().saturating_sub(1));
    for (at, line) in lines.iter().enumerate().take(last + 1).skip(open) {
        for byte in line.bytes() {
            if escaped {
                escaped = false;
                continue;
            }
            if quoted {
                match byte {
                    b'\\' => escaped = true,
                    b'"' => quoted = false,
                    _ => {}
                }
                continue;
            }
            match byte {
                b'"' => quoted = true,
                one if one == opener => depth += 1,
                one if one == closer => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

// How many rows one JSON string literal carries: each `\n` escape closes a row, and the one it ends on closes the last.
fn rows_of(literal: &str) -> usize {
    let body = literal.strip_prefix('"').unwrap_or(literal);
    let mut closed = 0usize;
    let mut ends_row = false;
    let mut at = 0usize;
    let bytes = body.as_bytes();
    while at < bytes.len() {
        match bytes[at] {
            b'"' => break,
            b'\\' => {
                ends_row = bytes.get(at + 1) == Some(&b'n');
                closed += usize::from(ends_row);
                at += 2;
            }
            _ => {
                ends_row = false;
                at += 1;
            }
        }
    }
    match closed {
        0 => 1,
        _ if ends_row => closed,
        _ => closed + 1,
    }
}

// One row ruff counts inside a cell, as the file's own line; a row past the cell's last stands on its last line.
pub(crate) fn place(cell: &Cell, row: usize) -> usize {
    let last = cell.rows.last().copied().unwrap_or(cell.open);
    cell.rows
        .get(row.saturating_sub(1))
        .copied()
        .unwrap_or(last)
}

// Where one line names a JSON key, when it does: a quoted word that is not itself inside a quoted value, and that a colon follows. A cell's outputs quote whole texts, and a key is the one place its quotes stand unescaped.
fn key(line: &str, name: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut from = 0usize;
    while let Some(rel) = line[from..].find('"') {
        let at = from + rel;
        let after = at + 1;
        let end = after + name.len();
        if line.get(after..end) == Some(name) && bytes.get(end) == Some(&b'"') {
            let escaped = at > 0 && bytes[at - 1] == b'\\';
            let tail = line[end + 1..].trim_start();
            if !escaped && tail.starts_with(':') {
                return Some(at);
            }
        }
        from = at + 1;
    }
    None
}

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["ipynb"];

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let lines = text.lines().count();
    let mut table = Table::new(lines, &LANGUAGE);
    for cell in cells(text) {
        let label = cell.kind.clone();
        let exact = format!("cell {} ({})", cell.index, cell.kind);
        table.span(cell.open - 1, cell.close - 1, Some(label), Some(exact));
    }
    table
}

// The kind of piece this line opens: `code`, `markdown` or `raw`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}
