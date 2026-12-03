// The JSON language's own staining: quoted names and values, numbers, the three literals, and its marks. A document has no comments.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The three bare words a document may hold.
const LITERALS: &[&str] = &["false", "null", "true"];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    for (line, raw) in (1usize..).zip(text.lines()) {
        let mut at = 0usize;
        let mut col = 0usize;
        while at < raw.len() {
            let ch = raw[at..].chars().next().unwrap();
            if ch == '"' {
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
            } else if ch.is_ascii_digit() || ch == '-' {
                let from = col;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_digit() || "+-.eE".contains(c)) {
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
