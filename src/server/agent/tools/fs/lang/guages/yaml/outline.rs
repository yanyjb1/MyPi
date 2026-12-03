// The YAML scan: where a block starts, how far its own indented body reaches, and what the block is called.
// The YAML sorter: every key line and every item line is a piece, and its own indented body is what it reaches over.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The shape of one line, as indentation and its first token read it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    // Nothing to own: a blank line, a comment, a document marker, a directive.
    Idle,

    // A mapping key, with or without a value on its own line.
    Key,

    // A `- ` item, with or without a key of its own.
    Item,
}

// How a line reads: its indentation in spaces, and what it opens. YAML forbids a tab in indentation and its parser refuses such a document whole, so a line carrying one opens nothing and no shape is guessed for it.
pub(crate) fn read(line: &str) -> (usize, Kind) {
    let mut lead = 0;
    let mut indent = 0;
    let mut spaces = true;
    for one in line.chars() {
        match one {
            ' ' => {
                lead += 1;
                if spaces {
                    indent += 1;
                }
            }
            '\t' => {
                lead += 1;
                spaces = false;
            }
            _ => break,
        }
    }
    if lead > indent {
        return (indent, Kind::Idle);
    }
    let text = &line[lead..];
    if text.is_empty()
        || text.starts_with('#')
        || text.starts_with("---")
        || text.starts_with("...")
    {
        return (indent, Kind::Idle);
    }
    if text.starts_with("%") {
        return (indent, Kind::Idle);
    }
    (indent, if dash(text) { Kind::Item } else { Kind::Key })
}

// Whether this text opens a `- ` item: a dash, then a space or the line's end.
fn dash(text: &str) -> bool {
    match text.strip_prefix('-') {
        Some(rest) => rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t'),
        None => false,
    }
}

// The name a block carries: a key without its colon, or an item's own key when it opens with one. `None` for a bare item and for a key that names nothing.
pub(crate) fn name(line: &str) -> Option<String> {
    let text = line.trim_start();
    let text = if dash(text) {
        text[1..].trim_start()
    } else {
        text
    };
    let (key, _) = split_key(text)?;
    let key = key.trim();
    (!key.is_empty()).then(|| key.to_string())
}

// What a key line opens below it.
pub(crate) enum Opens {
    // A `|` or `>` marker: the body below is a string, not structure.
    Scalar,

    // An empty value: the lines below are a nested mapping or sequence.
    Nested,

    // The value stands on its own line, so nothing is nested.
    No,
}

// What a key line opens below it: a block scalar's marker, an empty value, or a value of its own.
pub(crate) fn opens(line: &str) -> Opens {
    let text = line.trim_start();

    let text = if dash(text) {
        text[1..].trim_start()
    } else {
        text
    };

    // A bare marker line — `- |`, an item facing nothing but a scalar — opens a scalar with no key of its own.
    let Some((_, value)) = split_key(text) else {
        return if marker(text) {
            Opens::Scalar
        } else {
            Opens::No
        };
    };
    let value = value.trim();

    if marker(value) {
        Opens::Scalar
    } else if value.is_empty() {
        Opens::Nested
    } else {
        Opens::No
    }
}

// Whether this text is a block scalar's marker: `|` or `>`, then an optional chomping or indentation indicator.
fn marker(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(['|', '>']) else {
        return false;
    };
    rest.chars()
        .all(|one| matches!(one, '-' | '+') || one.is_ascii_digit())
}

// The key and the value of one `key: value` line, split at the first colon that ends a key. A colon inside a quoted key, a flow collection or a URL's own body does not end it.
fn split_key(text: &str) -> Option<(&str, &str)> {
    let mut quoted: Option<char> = None;
    let mut flow = 0usize;
    let mut escaped = false;
    for (at, one) in text.char_indices() {
        match quoted {
            Some(quote) => {
                if escaped {
                    escaped = false;
                } else if one == '\\' && quote == '"' {
                    escaped = true;
                } else if one == quote {
                    quoted = None;
                }
            }
            None => match one {
                '"' | '\'' => quoted = Some(one),
                '[' | '{' => flow += 1,
                ']' | '}' => flow = flow.saturating_sub(1),
                ':' if flow == 0 => {
                    let after = &text[at + 1..];
                    if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
                        return Some((&text[..at], after));
                    }
                }
                _ => {}
            },
        }
    }
    None
}

// How far a block opened at `open` reaches: while lines stay idle, or indented deeper than the opener, and the last line of that run that is not idle. A block whose body is indented no deeper than its opener owns only its own line.
pub(crate) fn extent(raw: &[&str], open: usize, indent: usize) -> usize {
    let mut close = open;
    let mut at = open + 1;
    while at < raw.len() {
        let (depth, kind) = read(raw[at]);
        if kind == Kind::Idle {
            at += 1;
            continue;
        }
        if depth <= indent {
            break;
        }
        close = at;
        at += 1;
    }
    close
}

// How far a block scalar's body runs from its marker line: every following line indented deeper than the marker's own line, blank lines included, up to the first line that is not. A sibling item or key at the marker's depth ends the body.
pub(crate) fn scalar(raw: &[&str], open: usize, indent: usize) -> usize {
    let mut at = open + 1;
    while at < raw.len() && (raw[at].trim().is_empty() || indent_of(raw[at]) > indent) {
        at += 1;
    }
    at.saturating_sub(1)
}

// How far one line is indented, in spaces; a tab opens no indented block.
fn indent_of(line: &str) -> usize {
    line.chars().take_while(|one| *one == ' ').count()
}

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let mut out = Table::new(raw.len(), &LANGUAGE);
    // A block scalar's body is a string, not structure: every line it covers is stepped over whole.
    let mut skip = 0usize;
    for (at, line) in raw.iter().enumerate() {
        if at < skip {
            continue;
        }
        let (indent, kind) = read(line);

        if kind == Kind::Idle {
            continue;
        }
        let label = match kind {
            Kind::Item => "item",
            _ => "key",
        };
        let exact = name(line).or_else(|| Some(line.trim().to_string()));

        match opens(line) {
            Opens::Scalar => {
                let close = scalar(&raw, at, indent);
                skip = close + 1;
                out.span(at, close, Some(label.to_string()), exact);
            }
            Opens::Nested => {
                let close = extent(&raw, at, indent);
                out.span(at, close, Some(label.to_string()), exact);
            }
            Opens::No => out.span(at, at, Some(label.to_string()), exact),
        }
    }
    out
}

// The kind of piece this line opens: `key` or `item`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}
