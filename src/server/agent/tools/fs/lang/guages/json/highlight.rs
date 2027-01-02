// The JSON/JSONC/JSON5 staining: strings, comments, numbers, literals, and punctuation.

use std::path::Path;

use super::parse::{Kind, kind};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The three bare words a document may hold.
const LITERALS: &[&str] = &["false", "null", "true"];

fn scan(text: &str, path: &Path) -> Vec<Stained> {
    let mode = kind(path);
    let comments = mode != Kind::Json;
    let json5 = mode == Kind::Json5;
    let mut out: Vec<Stained> = Vec::new();
    let mut in_block_comment = false;

    for (line, raw) in (1usize..).zip(text.lines()) {
        let mut at = 0usize;
        let mut col = 0usize;
        while at < raw.len() {
            if in_block_comment {
                let from = col;
                while at < raw.len() {
                    if raw.as_bytes()[at..].starts_with(b"*/") {
                        at += 2;
                        col += 2;
                        in_block_comment = false;
                        break;
                    }
                    let c = raw[at..].chars().next().unwrap();
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Comment,
                });
                continue;
            }

            if comments && raw.as_bytes()[at..].starts_with(b"//") {
                let from = col;
                let width: usize = raw[at..].chars().map(char::len_utf16).sum();
                out.push(Stained {
                    line,
                    from,
                    to: from + width,
                    ink: Ink::Comment,
                });
                break;
            }
            if comments && raw.as_bytes()[at..].starts_with(b"/*") {
                let from = col;
                at += 2;
                col += 2;
                in_block_comment = true;
                while at < raw.len() {
                    if raw.as_bytes()[at..].starts_with(b"*/") {
                        at += 2;
                        col += 2;
                        in_block_comment = false;
                        break;
                    }
                    let c = raw[at..].chars().next().unwrap();
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Comment,
                });
                continue;
            }

            let ch = raw[at..].chars().next().unwrap();
            if ch == '"' || (json5 && ch == '\'') {
                let quote = ch;
                let from = col;
                at += 1;
                col += 1;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if c == '\\' {
                        at += 1;
                        col += 1;
                        if at < raw.len() {
                            let next = raw[at..].chars().next().unwrap();
                            at += next.len_utf8();
                            col += next.len_utf16();
                        }
                        continue;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                    if c == quote {
                        break;
                    }
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::String,
                });
            } else if ch.is_ascii_digit()
                || ch == '-'
                || (json5 && (ch == '+' || ch == '.'))
            {
                let from = col;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    let ok = if json5 {
                        c.is_ascii_hexdigit() || "+-.eExX".contains(c)
                    } else {
                        c.is_ascii_digit() || "+-.eE".contains(c)
                    };
                    if !ok {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Number,
                });
            } else if ch.is_ascii_alphabetic() {
                let from = col;
                let start = at;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !c.is_ascii_alphabetic() {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                let word = &raw[start..at];
                if LITERALS.contains(&word) {
                    out.push(Stained {
                        line,
                        from,
                        to: col,
                        ink: Ink::Keyword,
                    });
                } else if json5 && matches!(word, "Infinity" | "NaN") {
                    out.push(Stained {
                        line,
                        from,
                        to: col,
                        ink: Ink::Number,
                    });
                }
            } else if "{}[],:".contains(ch) {
                let from = col;
                at += ch.len_utf8();
                col += ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Punctuation,
                });
            } else {
                at += ch.len_utf8();
                col += ch.len_utf16();
            }
        }
    }
    out
}
