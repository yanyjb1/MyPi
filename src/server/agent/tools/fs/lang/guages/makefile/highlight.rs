// The Makefile staining: comments, directives, targets, variable assignments, `$()` expansions, and strings.

use std::path::Path;

use super::parse::{is_assignment, is_directive, target_name};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    for (line, raw) in (1usize..).zip(text.lines()) {
        let trimmed = raw.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        let lead_bytes = raw.len() - trimmed.len();
        let lead_col: usize = raw[..lead_bytes].chars().map(char::len_utf16).sum();
        if trimmed.starts_with('#') {
            let w: usize = trimmed.chars().map(char::len_utf16).sum();
            out.push(Stained {
                line,
                from: lead_col,
                to: lead_col + w,
                ink: Ink::Comment,
            });
            continue;
        }

        if raw.starts_with('\t') {
            stain_inline(line, raw, 0, 0, &mut out);
            continue;
        }

        if is_directive(trimmed) {
            let kw_end = trimmed
                .find(|c: char| c.is_whitespace() || c == '(')
                .unwrap_or(trimmed.len());
            let w: usize = trimmed[..kw_end].chars().map(char::len_utf16).sum();
            out.push(Stained {
                line,
                from: lead_col,
                to: lead_col + w,
                ink: Ink::Keyword,
            });
            stain_inline(line, raw, lead_bytes + kw_end, lead_col + w, &mut out);
            continue;
        }

        if is_assignment(raw)
            && let Some((lhs_end, op_end)) = find_assignment_op(trimmed)
        {
            let name_trim = trimmed[..lhs_end].trim_end();
            let name_w: usize = name_trim.chars().map(char::len_utf16).sum();
            if name_w > 0 {
                out.push(Stained {
                    line,
                    from: lead_col,
                    to: lead_col + name_w,
                    ink: Ink::Variable,
                });
            }
            let op_start_col = lead_col + trimmed[..lhs_end].chars().map(char::len_utf16).sum::<usize>();
            let op_w: usize = trimmed[lhs_end..op_end].chars().map(char::len_utf16).sum();
            out.push(Stained {
                line,
                from: op_start_col,
                to: op_start_col + op_w,
                ink: Ink::Operator,
            });
            stain_inline(line, raw, lead_bytes + op_end, op_start_col + op_w, &mut out);
            continue;
        }

        if target_name(raw).is_some()
            && let Some(colon) = raw.find(':')
        {
            let name_w: usize = raw[..colon].trim_end().chars().map(char::len_utf16).sum();
            if name_w > 0 {
                out.push(Stained {
                    line,
                    from: 0,
                    to: name_w,
                    ink: Ink::Function,
                });
            }
            let colon_col: usize = raw[..colon].chars().map(char::len_utf16).sum();
            let colon_len = if raw[colon..].starts_with("::") { 2 } else { 1 };
            out.push(Stained {
                line,
                from: colon_col,
                to: colon_col + colon_len,
                ink: Ink::Punctuation,
            });
            stain_inline(line, raw, colon + colon_len, colon_col + colon_len, &mut out);
            continue;
        }

        stain_inline(line, raw, lead_bytes, lead_col, &mut out);
    }
    out
}

fn find_assignment_op(trimmed: &str) -> Option<(usize, usize)> {
    let bytes = trimmed.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i..].starts_with(b"::=") {
            return Some((i, i + 3));
        }
        if bytes[i..].starts_with(b":=")
            || bytes[i..].starts_with(b"?=")
            || bytes[i..].starts_with(b"+=")
            || bytes[i..].starts_with(b"!=")
        {
            return Some((i, i + 2));
        }
        if bytes[i] == b'=' {
            return Some((i, i + 1));
        }
    }
    None
}

fn stain_inline(
    line: usize,
    raw: &str,
    mut at: usize,
    mut col: usize,
    out: &mut Vec<Stained>,
) {
    while at < raw.len() {
        let ch = raw[at..].chars().next().unwrap();
        if ch == '#' {
            let w: usize = raw[at..].chars().map(char::len_utf16).sum();
            out.push(Stained {
                line,
                from: col,
                to: col + w,
                ink: Ink::Comment,
            });
            break;
        }
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let from = col;
            at += 1;
            col += 1;
            while at < raw.len() {
                let c = raw[at..].chars().next().unwrap();
                if c == '\\' && quote == '"' {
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
            continue;
        }
        if ch == '$' {
            let from = col;
            at += 1;
            col += 1;
            if let Some(open) = raw[at..].chars().next() {
                if open == '(' || open == '{' {
                    let close = if open == '(' { ')' } else { '}' };
                    let mut depth = 1usize;
                    at += 1;
                    col += 1;
                    while at < raw.len() && depth > 0 {
                        let c = raw[at..].chars().next().unwrap();
                        if c == open {
                            depth += 1;
                        } else if c == close {
                            depth -= 1;
                        }
                        at += c.len_utf8();
                        col += c.len_utf16();
                    }
                } else {
                    at += open.len_utf8();
                    col += open.len_utf16();
                }
            }
            out.push(Stained {
                line,
                from,
                to: col,
                ink: Ink::Variable,
            });
            continue;
        }
        at += ch.len_utf8();
        col += ch.len_utf16();
    }
}
