// The Ruby staining: comments, strings, heredocs, symbols, instance/class/global variables, keywords, constants, numbers, and calls.

use std::path::Path;

use super::outline::heredoc_label;
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

const KEYWORDS: &[&str] = &[
    "BEGIN",
    "END",
    "alias",
    "and",
    "attr_accessor",
    "attr_reader",
    "attr_writer",
    "begin",
    "break",
    "case",
    "class",
    "def",
    "defined?",
    "do",
    "else",
    "elsif",
    "end",
    "ensure",
    "extend",
    "false",
    "for",
    "if",
    "in",
    "include",
    "module",
    "next",
    "nil",
    "not",
    "or",
    "prepend",
    "private",
    "protected",
    "public",
    "raise",
    "redo",
    "require",
    "require_relative",
    "rescue",
    "retry",
    "return",
    "self",
    "super",
    "then",
    "true",
    "undef",
    "unless",
    "until",
    "when",
    "while",
    "yield",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut in_doc = false;
    let mut heredoc: Option<(String, bool)> = None;

    for (line, raw) in (1usize..).zip(text.lines()) {
        let full_w: usize = raw.chars().map(char::len_utf16).sum();
        if in_doc {
            if full_w > 0 {
                out.push(Stained {
                    line,
                    from: 0,
                    to: full_w,
                    ink: Ink::Comment,
                });
            }
            if raw.starts_with("=end") {
                in_doc = false;
            }
            continue;
        }
        if let Some((ref marker, indented)) = heredoc {
            let candidate = if indented { raw.trim_start() } else { raw };
            let closes = candidate.trim_end() == marker;
            if full_w > 0 {
                out.push(Stained {
                    line,
                    from: 0,
                    to: full_w,
                    ink: if closes { Ink::Keyword } else { Ink::String },
                });
            }
            if closes {
                heredoc = None;
            }
            continue;
        }
        if raw.starts_with("=begin") {
            in_doc = true;
            if full_w > 0 {
                out.push(Stained {
                    line,
                    from: 0,
                    to: full_w,
                    ink: Ink::Comment,
                });
            }
            continue;
        }

        let mut at = 0usize;
        let mut col = 0usize;
        while at < raw.len() {
            let bytes = &raw.as_bytes()[at..];
            if bytes[0] == b'#' {
                let w: usize = raw[at..].chars().map(char::len_utf16).sum();
                out.push(Stained {
                    line,
                    from: col,
                    to: col + w,
                    ink: Ink::Comment,
                });
                break;
            }
            if bytes.starts_with(b"<<")
                && let Some((label, indented, consumed)) = heredoc_label(&raw[at + 2..])
            {
                let span_w: usize = raw[at..at + 2 + consumed].chars().map(char::len_utf16).sum();
                out.push(Stained {
                    line,
                    from: col,
                    to: col + span_w,
                    ink: Ink::Keyword,
                });
                heredoc = Some((label, indented));
                at += 2 + consumed;
                col += span_w;
                continue;
            }

            let ch = raw[at..].chars().next().unwrap();
            if ch == '\'' || ch == '"' {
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
            } else if ch == ':'
                && bytes.get(1).is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
                && (at == 0 || !raw.as_bytes()[at - 1].is_ascii_alphanumeric())
            {
                let from = col;
                at += 1;
                col += 1;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_alphanumeric() || matches!(c, '_' | '?' | '!')) {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::String,
                });
            } else if ch == '@' || ch == '$' {
                let from = col;
                at += 1;
                col += 1;
                if ch == '@' && raw[at..].starts_with('@') {
                    at += 1;
                    col += 1;
                }
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_alphanumeric() || c == '_') {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Variable,
                });
            } else if ch.is_ascii_digit() {
                let from = col;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.')) {
                        break;
                    }
                    if c == '.' && raw.as_bytes().get(at + 1) == Some(&b'.') {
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
            } else if ch.is_ascii_alphabetic() || ch == '_' {
                let from = col;
                let start = at;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_alphanumeric() || matches!(c, '_' | '?' | '!')) {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                let word = &raw[start..at];
                let ink = if KEYWORDS.contains(&word) {
                    Some(Ink::Keyword)
                } else if raw[at..].starts_with('(') {
                    Some(Ink::Function)
                } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    Some(Ink::Type)
                } else {
                    None
                };
                if let Some(ink) = ink {
                    out.push(Stained {
                        line,
                        from,
                        to: col,
                        ink,
                    });
                }
            } else if "{}[](),;:.".contains(ch) {
                let from = col;
                at += ch.len_utf8();
                col += ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Punctuation,
                });
            } else if "+-*/%=!<>&|^~?".contains(ch) {
                let from = col;
                at += ch.len_utf8();
                col += ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Operator,
                });
            } else {
                at += ch.len_utf8();
                col += ch.len_utf16();
            }
        }
    }
    out
}
