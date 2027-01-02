// The PHP 8+ staining: tags, comments, strings, heredocs, variables, keywords, types, numbers, calls, and operators.

use std::path::Path;

use super::outline::heredoc_label;
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

const KEYWORDS: &[&str] = &[
    "abstract",
    "and",
    "array",
    "as",
    "break",
    "callable",
    "case",
    "catch",
    "class",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "fn",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "include_once",
    "instanceof",
    "insteadof",
    "interface",
    "isset",
    "list",
    "match",
    "namespace",
    "new",
    "null",
    "or",
    "parent",
    "print",
    "private",
    "protected",
    "public",
    "readonly",
    "require",
    "require_once",
    "return",
    "self",
    "static",
    "switch",
    "throw",
    "trait",
    "true",
    "try",
    "unset",
    "use",
    "var",
    "while",
    "xor",
    "yield",
];

const BUILTIN_TYPES: &[&str] = &[
    "bool", "float", "int", "iterable", "mixed", "never", "object", "resource", "string", "void",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut in_block_comment = false;
    let mut heredoc: Option<String> = None;

    for (line, raw) in (1usize..).zip(text.lines()) {
        if let Some(ref marker) = heredoc {
            let trimmed = raw.trim_start();
            let width: usize = raw.chars().map(char::len_utf16).sum();
            let closes = trimmed == marker
                || trimmed
                    .strip_prefix(marker.as_str())
                    .is_some_and(|r| r.starts_with([';', ',', ')', ']']));
            if width > 0 {
                out.push(Stained {
                    line,
                    from: 0,
                    to: width,
                    ink: if closes { Ink::Keyword } else { Ink::String },
                });
            }
            if closes {
                heredoc = None;
            }
            continue;
        }

        let mut at = 0usize;
        let mut col = 0usize;
        while at < raw.len() {
            let bytes = &raw.as_bytes()[at..];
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
            if bytes.starts_with(b"<?php") {
                out.push(Stained {
                    line,
                    from: col,
                    to: col + 5,
                    ink: Ink::Keyword,
                });
                at += 5;
                col += 5;
                continue;
            }
            if bytes.starts_with(b"<?=") {
                out.push(Stained {
                    line,
                    from: col,
                    to: col + 3,
                    ink: Ink::Keyword,
                });
                at += 3;
                col += 3;
                continue;
            }
            if bytes.starts_with(b"?>") {
                out.push(Stained {
                    line,
                    from: col,
                    to: col + 2,
                    ink: Ink::Keyword,
                });
                at += 2;
                col += 2;
                continue;
            }
            if bytes.starts_with(b"//") || (bytes[0] == b'#' && bytes.get(1) != Some(&b'[')) {
                let w: usize = raw[at..].chars().map(char::len_utf16).sum();
                out.push(Stained {
                    line,
                    from: col,
                    to: col + w,
                    ink: Ink::Comment,
                });
                break;
            }
            if bytes.starts_with(b"/*") {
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
            if bytes.starts_with(b"<<<")
                && let Some(label) = heredoc_label(&raw[at + 3..])
            {
                let w: usize = raw[at..].chars().map(char::len_utf16).sum();
                out.push(Stained {
                    line,
                    from: col,
                    to: col + w,
                    ink: Ink::Keyword,
                });
                heredoc = Some(label);
                break;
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
            } else if ch == '$' {
                let from = col;
                at += 1;
                col += 1;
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
                    if !(c.is_ascii_alphanumeric() || c == '_') {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                let word = &raw[start..at];
                let lower = word.to_ascii_lowercase();
                let ink = if KEYWORDS.contains(&lower.as_str()) {
                    Some(Ink::Keyword)
                } else if BUILTIN_TYPES.contains(&lower.as_str()) {
                    Some(Ink::Type)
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
            } else if "{}[](),;:\\".contains(ch) {
                let from = col;
                at += ch.len_utf8();
                col += ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Punctuation,
                });
            } else if "+-*/%=!<>&|^~?.@#".contains(ch) {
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
