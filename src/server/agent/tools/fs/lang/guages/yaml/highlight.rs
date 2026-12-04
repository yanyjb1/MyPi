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
    let rows: Vec<&str> = text.lines().collect();
    let mut out: Vec<Stained> = Vec::new();
    let mut at = 0usize;
    while at < rows.len() {
        let line = at + 1;
        out.extend(head_line(line, rows[at]));
        let spent = scalar(rows[at], &rows[at..]);
        let stop = (at + spent).min(rows.len());
        for (k, body) in rows[at + 1..stop].iter().enumerate() {
            let (edges, width) = crate::server::agent::tools::fs::lang::units(body);
            let indent = body.len() - body.trim_start().len();
            let from = edges.get(indent).copied().unwrap_or(width);
            if from < width {
                out.push(Stained {
                    line: line + k + 1,
                    from,
                    to: width,
                    ink: Ink::String,
                });
            }
        }
        at += spent;
    }
    out
}

// How many rows a block scalar at `raw` swallows: its marker line plus every body line indented deeper, blank lines included.
fn scalar(raw: &str, rows: &[&str]) -> usize {
    let trimmed = raw.trim_start();
    let (key, _) = match trimmed.split_once(':') {
        Some(pair) => pair,
        None => return 1,
    };
    let value = key.len() + 1;
    let tail = trimmed[value..].trim();
    if tail.is_empty() || !(tail.starts_with('|') || tail.starts_with('>')) {
        return 1;
    }
    let indent = raw.len() - raw.trim_start().len();
    let mut spent = 1usize;
    for next in &rows[1..] {
        let lead = next.len() - next.trim_start().len();
        if !next.trim().is_empty() && lead <= indent {
            break;
        }
        spent += 1;
    }
    spent
}

fn head_line(line: usize, text: &str) -> Vec<Stained> {
    let width: usize = text.chars().map(char::len_utf16).sum();
    let mut out: Vec<Stained> = Vec::new();
    let mut pos = 0usize;
    let mut ci = 0usize;
    let mut col = 0usize;
    while pos < text.len() {
        let ch = text[pos..].chars().next().unwrap();
        if ch == '#'
            && (pos == 0
                || text[..pos]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace))
        {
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
            let start = ci;
            pos += ch.len_utf8();
            ci += 1;
            col += ch.len_utf16();
            while pos < text.len() {
                let c = text[pos..].chars().next().unwrap();
                if c == '\\' {
                    pos += c.len_utf8();
                    ci += 1;
                    col += c.len_utf16();
                    if pos < text.len() {
                        let n = text[pos..].chars().next().unwrap();
                        pos += n.len_utf8();
                        ci += 1;
                        col += n.len_utf16();
                    }
                    continue;
                }
                pos += c.len_utf8();
                ci += 1;
                col += c.len_utf16();
                if c == ch || c == '\n' {
                    break;
                }
            }
            if ci > start + 1 {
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
            while pos < text.len() {
                let c = text[pos..].chars().next().unwrap();
                if c.is_whitespace() {
                    break;
                }
                pos += c.len_utf8();
                ci += 1;
                col += c.len_utf16();
            }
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
            let start = pos;
            while pos < text.len() {
                let c = text[pos..].chars().next().unwrap();
                if !(c.is_ascii_alphanumeric() || "_-~".contains(c)) {
                    break;
                }
                pos += c.len_utf8();
                ci += 1;
                col += c.len_utf16();
            }
            let word = &text[start..pos];
            let key = text[pos..]
                .chars()
                .next()
                .is_some_and(|next| next == ':' || next == ' ' || next == '\n');
            let ink = if LITERALS.contains(&word) {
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
            pos += ch.len_utf8();
            ci += 1;
            col += ch.len_utf16();
            out.push(Stained {
                line,
                from,
                to: col,
                ink: Ink::Punctuation,
            });
            continue;
        }
        pos += ch.len_utf8();
        ci += 1;
        col += ch.len_utf16();
    }
    out
}
