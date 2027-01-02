// The Dockerfile staining: instructions, comments, strings, variables, flags, and heredoc bodies.

use std::path::Path;

use super::parse::{detect_escape, heredoc_markers, strip_continuation};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let lines: Vec<&str> = text.lines().collect();
    let esc = detect_escape(&lines);
    let mut out: Vec<Stained> = Vec::new();
    let mut continuing = false;
    let mut pending_heredocs: Vec<(String, bool)> = Vec::new();
    let mut active_heredoc: Option<(String, bool)> = None;

    for (idx, raw) in lines.iter().enumerate() {
        let line = idx + 1;
        if let Some((ref marker, strip_tabs)) = active_heredoc {
            let candidate = if strip_tabs {
                raw.trim_start_matches('\t')
            } else {
                *raw
            };
            let width: usize = raw.chars().map(char::len_utf16).sum();
            if candidate.trim_end() == marker {
                if width > 0 {
                    out.push(Stained {
                        line,
                        from: 0,
                        to: width,
                        ink: Ink::Keyword,
                    });
                }
                active_heredoc = if pending_heredocs.is_empty() {
                    None
                } else {
                    Some(pending_heredocs.remove(0))
                };
            } else if width > 0 {
                out.push(Stained {
                    line,
                    from: 0,
                    to: width,
                    ink: Ink::String,
                });
            }
            continue;
        }

        let trimmed = raw.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        let lead_bytes = raw.len() - trimmed.len();
        let lead_col: usize = raw[..lead_bytes].chars().map(char::len_utf16).sum();
        if trimmed.starts_with('#') {
            let width: usize = trimmed.chars().map(char::len_utf16).sum();
            out.push(Stained {
                line,
                from: lead_col,
                to: lead_col + width,
                ink: Ink::Comment,
            });
            continue;
        }

        let mut at = lead_bytes;
        let mut col = lead_col;
        let mut is_from = false;
        if !continuing {
            let kw_end = raw[at..]
                .find(char::is_whitespace)
                .map(|n| at + n)
                .unwrap_or(raw.len());
            let kw = &raw[at..kw_end];
            is_from = kw.eq_ignore_ascii_case("FROM");
            let kw_width: usize = kw.chars().map(char::len_utf16).sum();
            out.push(Stained {
                line,
                from: col,
                to: col + kw_width,
                ink: Ink::Keyword,
            });
            at = kw_end;
            col += kw_width;
        }

        stain_rest(line, raw, at, col, is_from, &mut out);

        pending_heredocs.extend(heredoc_markers(raw));
        continuing = strip_continuation(raw, esc).is_some();
        if !continuing && !pending_heredocs.is_empty() {
            active_heredoc = Some(pending_heredocs.remove(0));
        }
    }
    out
}

fn stain_rest(
    line: usize,
    raw: &str,
    mut at: usize,
    mut col: usize,
    is_from: bool,
    out: &mut Vec<Stained>,
) {
    let mut expect_stage = false;
    while at < raw.len() {
        let ch = raw[at..].chars().next().unwrap();
        if ch.is_whitespace() {
            at += ch.len_utf8();
            col += ch.len_utf16();
            continue;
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
            if raw[at..].starts_with('{') {
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    at += c.len_utf8();
                    col += c.len_utf16();
                    if c == '}' {
                        break;
                    }
                }
            } else {
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_alphanumeric() || c == '_') {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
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
        if raw[at..].starts_with("--") {
            let from = col;
            let end = raw[at..]
                .find(|c: char| c.is_whitespace() || c == '=')
                .map(|n| at + n)
                .unwrap_or(raw.len());
            let w: usize = raw[at..end].chars().map(char::len_utf16).sum();
            out.push(Stained {
                line,
                from,
                to: from + w,
                ink: Ink::Operator,
            });
            at = end;
            col += w;
            continue;
        }
        if is_from && ch.is_ascii_alphabetic() {
            let from = col;
            let end = raw[at..]
                .find(char::is_whitespace)
                .map(|n| at + n)
                .unwrap_or(raw.len());
            let word = &raw[at..end];
            let w: usize = word.chars().map(char::len_utf16).sum();
            if expect_stage {
                out.push(Stained {
                    line,
                    from,
                    to: from + w,
                    ink: Ink::Type,
                });
                expect_stage = false;
            } else if word.eq_ignore_ascii_case("AS") {
                out.push(Stained {
                    line,
                    from,
                    to: from + w,
                    ink: Ink::Keyword,
                });
                expect_stage = true;
            }
            at = end;
            col += w;
            continue;
        }
        if matches!(ch, '\\' | '=' | '|' | '&' | ';') {
            let from = col;
            at += ch.len_utf8();
            col += ch.len_utf16();
            out.push(Stained {
                line,
                from,
                to: col,
                ink: Ink::Operator,
            });
            continue;
        }
        at += ch.len_utf8();
        col += ch.len_utf16();
    }
}
