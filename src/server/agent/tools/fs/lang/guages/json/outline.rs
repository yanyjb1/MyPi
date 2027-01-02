// The JSON sorter: a container's two bracket lines are its piece, and nothing inside is numbered.

use std::path::Path;

use super::LANGUAGE;
use super::parse::{Kind, kind};
use crate::server::agent::tools::fs::lang::{Line, Table};

// One file's line table.
pub(crate) fn table(path: &Path, text: &str) -> Table {
    let mut out = Table::new(text.lines().count(), &LANGUAGE);
    for shape in shapes(text, kind(path)) {
        let exact = shape.key.clone();
        out.span(
            shape.open - 1,
            shape.close - 1,
            Some("container".to_string()),
            exact,
        );
    }
    out
}

// The kind of piece this line opens: `container`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

// One container of a document: the line it opens on, the line it closes on, and the key that names it when one does.
pub(crate) struct Shape {
    // 1-based.
    pub(crate) open: usize,

    // 1-based, equal to `open` when the whole container stands on one line.
    pub(crate) close: usize,

    // The key standing before the opening bracket, without its quotes; `None` for an unnamed element of a list.
    pub(crate) key: Option<String>,
}

// One bracket still open while the lines are read.
struct Open {
    line: usize,
    key: Option<String>,
}

// Every container of one document, in the order its brackets close. A document whose brackets do not pair answers nothing: its own parser has already refused it.
fn shapes(text: &str, mode: Kind) -> Vec<Shape> {
    let comments = mode != Kind::Json;
    let json5 = mode == Kind::Json5;
    let mut out: Vec<Shape> = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut in_block_comment = false;
    let mut in_multiline_quote: Option<char> = None;

    for (at, line) in text.lines().enumerate() {
        let mut quoted: Option<char> = in_multiline_quote.take();
        let mut escaped = false;
        let bytes = line.as_bytes();
        let mut i = 0usize;

        while i < line.len() {
            if in_block_comment {
                if bytes[i..].starts_with(b"*/") {
                    in_block_comment = false;
                    i += 2;
                } else {
                    i += line[i..].chars().next().unwrap().len_utf8();
                }
                continue;
            }
            let ch = line[i..].chars().next().unwrap();
            let step = ch.len_utf8();

            if let Some(q) = quoted {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    if json5 && i + step == line.len() {
                        in_multiline_quote = Some(q);
                    } else {
                        escaped = true;
                    }
                } else if ch == q {
                    quoted = None;
                }
                i += step;
                continue;
            }

            if comments && bytes[i..].starts_with(b"//") {
                break;
            }
            if comments && bytes[i..].starts_with(b"/*") {
                in_block_comment = true;
                i += 2;
                continue;
            }

            match ch {
                '"' => quoted = Some('"'),
                '\'' if json5 => quoted = Some('\''),
                '{' | '[' => stack.push(Open {
                    line: at,
                    key: key(&line[..i], json5),
                }),
                '}' | ']' => {
                    let Some(held) = stack.pop() else {
                        return Vec::new();
                    };
                    out.push(Shape {
                        open: held.line + 1,
                        close: at + 1,
                        key: held.key,
                    });
                }
                _ => {}
            }
            i += step;
        }
    }
    if stack.is_empty() { out } else { Vec::new() }
}

// The key a bracket is introduced by: the last one named before it on its own line, so `{"a": 1, "b": {` names `b`.
fn key(head: &str, json5: bool) -> Option<String> {
    let (before, _) = head.rsplit_once(':')?;
    let before = before
        .rsplit([',', '{', '['])
        .next()
        .unwrap_or(before)
        .trim();
    if let Some(inner) = before.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return (!inner.is_empty()).then(|| inner.to_string());
    }
    if json5 {
        if let Some(inner) = before.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            return (!inner.is_empty()).then(|| inner.to_string());
        }
        if !before.is_empty()
            && before
                .chars()
                .all(|c| c == '$' || c == '_' || c.is_alphanumeric())
        {
            return Some(before.to_string());
        }
    }
    None
}
