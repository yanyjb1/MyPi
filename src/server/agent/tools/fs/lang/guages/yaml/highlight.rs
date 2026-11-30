// The YAML language's own staining: comments, quotes and block scalars, its literals, anchors and marks.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The bare words a document may hold.
const LITERALS: &[&str] = &[
    "False", "No", "Null", "Off", "On", "True", "Yes", "false", "no", "null", "off", "on", "true",
    "yes", "~",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut rows: Vec<&str> = text.lines().collect();
    let mut line = 1usize;
    while let Some(raw) = rows.first().copied() {
        let (held, spent) = scalar(raw, &rows);
        out.extend(one(line, &held));
        line += spent;
        rows.drain(..spent);
    }
    out
}

// A block scalar's own lines, when this one opens it: its body is a string from the next line down, until the indent falls back.
fn scalar(raw: &str, rows: &[&str]) -> (String, usize) {
    let trimmed = raw.trim_start();
    let (key, _) = match trimmed.split_once(':') {
        Some(pair) => pair,
        None => return (raw.to_string(), 1),
    };
    let value = key.len() + 1;
    let tail = trimmed[value..].trim();
    if tail.is_empty() || !(tail.starts_with('|') || tail.starts_with('>')) {
        return (raw.to_string(), 1);
    }
    let indent = raw.len() - raw.trim_start().len();
    let mut held = raw.to_string();
    let mut spent = 1usize;
    for next in &rows[1..] {
        let lead = next.len() - next.trim_start().len();
        if !next.trim().is_empty() && lead <= indent {
            break;
        }
        held.push('\n');
        held.push_str(next);
        spent += 1;
    }
    (held, spent)
}

// One line, its block-scalar body included: a scalar body is all string, and everything else reads as a document line.
fn one(line: usize, text: &str) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut rows = text.split('\n');
    if let Some(head) = rows.next() {
        out.extend(head_line(line, head));
    }
    for (back, body) in rows.enumerate() {
        let (at, width) = crate::server::agent::tools::fs::lang::units(body);
        let indent = body.len() - body.trim_start().len();
        let from = at.get(indent).copied().unwrap_or(width);
        if from < width {
            out.push(Stained {
                line: line + back + 1,
                from,
                to: width,
                ink: Ink::String,
            });
        }
    }
    out
}

fn head_line(line: usize, text: &str) -> Vec<Stained> {
    let (at, width) = crate::server::agent::tools::fs::lang::units(text);
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<Stained> = Vec::new();
    let mut index = 0usize;
    let mut col = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '#' && (index == 0 || chars[index - 1].is_whitespace()) {
            out.push(Stained {
                line,
                from: col,
                to: width,
                ink: Ink::Comment,
            });
            break;
        }
        if ch == '"' || ch == '\'' {
            let from = col;
            let start = index;
            index += 1;
            while index < chars.len() {
                if chars[index] == '\\' {
                    index += 2;
                    continue;
                }
                if chars[index] == ch || chars[index] == '\n' {
                    index += 1;
                    break;
                }
                index += 1;
            }
            col = at[index.min(at.len() - 1)];
            if index > start + 1 {
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::String,
                });
            }
            continue;
        }
        if ch == '&' || ch == '*' || ch == '!' {
            let from = col;
            while index < chars.len() && !chars[index].is_whitespace() {
                index += 1;
            }
            col = at[index.min(at.len() - 1)];
            out.push(Stained {
                line,
                from,
                to: col,
                ink: Ink::Type,
            });
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '~' {
            let from = col;
            let start: usize = index;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || "_-~".contains(chars[index]))
            {
                index += 1;
            }
            col = at[index.min(at.len() - 1)];
            let word: String = chars[start..index].iter().collect();
            let key = chars
                .get(index)
                .is_some_and(|next| *next == ':' || *next == ' ' || *next == '\n');
            let ink = if LITERALS.contains(&word.as_str()) {
                Ink::Keyword
            } else if key {
                Ink::Function
            } else {
                continue;
            };
            out.push(Stained {
                line,
                from,
                to: col,
                ink,
            });
            continue;
        }
        if "-[]{},:|>".contains(ch) {
            let from = col;
            col = at[index] + ch.len_utf16();
            out.push(Stained {
                line,
                from,
                to: col,
                ink: Ink::Punctuation,
            });
            index += 1;
            continue;
        }
        col = at[index] + ch.len_utf16();
        index += 1;
    }
    out
}
