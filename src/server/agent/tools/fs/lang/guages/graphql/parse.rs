// Zero-dependency GraphQL syntax gate: checks balanced delimiters, strings, and triple-quoted block strings.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Whether one GraphQL document passes the built-in syntax gate.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

fn judge(text: &str) -> Outcome {
    let bytes = text.as_bytes();
    let mut stack: Vec<(u8, usize, usize)> = Vec::new();
    let mut line = 1usize;
    let mut col = 1usize;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"\"\"\"") {
            let start_line = line;
            let start_col = col;
            i += 3;
            col += 3;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i..].starts_with(b"\\\"\"\"") {
                    i += 4;
                    col += 4;
                    continue;
                }
                if bytes[i..].starts_with(b"\"\"\"") {
                    i += 3;
                    col += 3;
                    closed = true;
                    break;
                }
                if bytes[i] == b'\n' {
                    line += 1;
                    col = 1;
                } else {
                    col += 1;
                }
                i += 1;
            }
            if !closed {
                return fail(
                    start_line,
                    start_col,
                    "unterminated block string `\"\"\"`".to_string(),
                );
            }
            continue;
        }
        if b == b'"' {
            let start_line = line;
            let start_col = col;
            i += 1;
            col += 1;
            let mut closed = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'\n' {
                    break;
                }
                if c == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    col += 2;
                    continue;
                }
                i += 1;
                col += 1;
                if c == b'"' {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return fail(start_line, start_col, "unterminated string literal `\"`".to_string());
            }
            continue;
        }

        match b {
            b'{' | b'(' | b'[' => stack.push((b, line, col)),
            b'}' | b')' | b']' => {
                let expected = match b {
                    b'}' => b'{',
                    b')' => b'(',
                    _ => b'[',
                };
                match stack.pop() {
                    Some((open, _, _)) if open == expected => {}
                    Some((open, open_line, _)) => {
                        return fail(
                            line,
                            col,
                            format!(
                                "mismatched `{}` for `{}` opened at line {open_line}",
                                b as char, open as char
                            ),
                        );
                    }
                    None => {
                        return fail(line, col, format!("unexpected closing `{}`", b as char));
                    }
                }
            }
            b'\n' => {
                line += 1;
                col = 1;
                i += 1;
                continue;
            }
            _ => {}
        }
        i += 1;
        col += 1;
    }

    if let Some((open, open_line, open_col)) = stack.pop() {
        return fail(open_line, open_col, format!("unclosed `{}`", open as char));
    }
    Outcome::Parsed
}

fn fail(line: usize, column: usize, message: String) -> Outcome {
    Outcome::Unparsed(Unparsed {
        line: Some(line),
        column: Some(column),
        message,
    })
}
