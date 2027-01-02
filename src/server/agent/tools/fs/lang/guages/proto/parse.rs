// Zero-dependency Protocol Buffers syntax gate: checks balanced delimiters, comments, and string literals.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Whether one `.proto` file passes the built-in syntax gate.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

fn judge(text: &str) -> Outcome {
    let bytes = text.as_bytes();
    let mut stack: Vec<(u8, usize, usize)> = Vec::new();
    let mut line = 1usize;
    let mut col = 1usize;
    let mut i = 0usize;
    let mut in_block_comment: Option<(usize, usize)> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some((start_line, start_col)) = in_block_comment {
            if bytes[i..].starts_with(b"*/") {
                in_block_comment = None;
                i += 2;
                col += 2;
                continue;
            }
            if b == b'\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
            if i == bytes.len() {
                return fail(start_line, start_col, "unterminated block comment `/*`".to_string());
            }
            continue;
        }

        if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            in_block_comment = Some((line, col));
            i += 2;
            col += 2;
            continue;
        }

        if b == b'"' || b == b'\'' {
            let quote = b;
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
                if c == quote {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return fail(
                    start_line,
                    start_col,
                    format!("unterminated string literal `{}`", quote as char),
                );
            }
            continue;
        }

        match b {
            b'{' | b'(' | b'[' => {
                stack.push((b, line, col));
            }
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

    if let Some((start_line, start_col)) = in_block_comment {
        return fail(
            start_line,
            start_col,
            "unterminated block comment `/*`".to_string(),
        );
    }
    if let Some((open, open_line, open_col)) = stack.pop() {
        return fail(
            open_line,
            open_col,
            format!("unclosed `{}`", open as char),
        );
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
