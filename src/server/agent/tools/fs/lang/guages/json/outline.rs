// The JSON sorter: a container's two bracket lines are its piece, and nothing inside is numbered.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let mut out = Table::new(text.lines().count(), &LANGUAGE);
    for shape in shapes(text) {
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

// The JSON scan: which line each container opens and closes on, read off the brackets with string bodies blanked first.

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
pub(crate) fn shapes(text: &str) -> Vec<Shape> {
    let mut out: Vec<Shape> = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let mut quoted = false;
        let mut escaped = false;
        for (col, ch) in line.char_indices() {
            if quoted {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    quoted = false;
                }
                continue;
            }
            match ch {
                '"' => quoted = true,
                '{' | '[' => stack.push(Open {
                    line: at,
                    key: key(&line[..col]),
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
        }
    }
    if stack.is_empty() { out } else { Vec::new() }
}

// The key a bracket is introduced by: the last one named before it on its own line, so `{"a": 1, "b": {` names `b`.
fn key(head: &str) -> Option<String> {
    let (before, _) = head.rsplit_once(':')?;
    let before = before
        .rsplit([',', '{', '['])
        .next()
        .unwrap_or(before)
        .trim();
    let key = before.strip_prefix('"')?.strip_suffix('"')?;
    (!key.is_empty()).then(|| key.to_string())
}
