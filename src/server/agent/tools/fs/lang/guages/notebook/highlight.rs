// The notebook language's own staining: a notebook is one JSON document, so its keys, its strings and its numbers.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The bare words a document may hold.
const LITERALS: &[&str] = &["false", "null", "true"];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    for (line, raw) in (1usize..).zip(text.lines()) {
        let mut pos = 0usize;
        let mut col = 0usize;
        while pos < raw.len() {
            let ch = raw[pos..].chars().next().unwrap();
            if ch == '"' {
                let from = col;
                pos += ch.len_utf8();
                col += ch.len_utf16();
                while pos < raw.len() {
                    let c = raw[pos..].chars().next().unwrap();
                    if c == '\\' {
                        pos += c.len_utf8();
                        col += c.len_utf16();
                        if pos < raw.len() {
                            let next = raw[pos..].chars().next().unwrap();
                            pos += next.len_utf8();
                            col += next.len_utf16();
                        }
                        continue;
                    }
                    pos += c.len_utf8();
                    col += c.len_utf16();
                    if c == '"' {
                        break;
                    }
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::String,
                });
                continue;
            }
            if ch.is_ascii_digit() || ch == '-' {
                let from = col;
                while pos < raw.len() {
                    let c = raw[pos..].chars().next().unwrap();
                    if !(c.is_ascii_digit() || "+-.eE".contains(c)) {
                        break;
                    }
                    pos += c.len_utf8();
                    col += c.len_utf16();
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Number,
                });
                continue;
            }
            if ch.is_ascii_alphabetic() {
                let from = col;
                let start = pos;
                while pos < raw.len() {
                    let c = raw[pos..].chars().next().unwrap();
                    if !c.is_ascii_alphabetic() {
                        break;
                    }
                    pos += c.len_utf8();
                    col += c.len_utf16();
                }
                let word = &raw[start..pos];
                if LITERALS.contains(&word) {
                    out.push(Stained {
                        line,
                        from,
                        to: col,
                        ink: Ink::Keyword,
                    });
                }
                continue;
            }
            if "{}[],:".contains(ch) {
                let from = col;
                pos += ch.len_utf8();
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
            col += ch.len_utf16();
        }
    }
    out
}
