// Zero-dependency HCL / Terraform syntax gate: checks balanced delimiters, strings, block comments, and heredocs.

use std::path::Path;
use std::sync::Arc;

use super::outline::find_heredoc;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Whether one HCL / Terraform file passes the built-in syntax gate.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

fn judge(text: &str) -> Outcome {
    let lines: Vec<&str> = text.lines().collect();
    let mut stack: Vec<(u8, usize, usize)> = Vec::new();
    let mut in_block_comment: Option<(usize, usize)> = None;
    let mut heredoc: Option<(String, bool, usize)> = None;

    for (idx, raw) in lines.iter().enumerate() {
        let line = idx + 1;
        if let Some((ref marker, indented, _)) = heredoc {
            let candidate = if indented { raw.trim() } else { raw.trim_end() };
            if candidate == marker {
                heredoc = None;
            }
            continue;
        }

        let bytes = raw.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if in_block_comment.is_some() {
                if bytes[i..].starts_with(b"*/") {
                    in_block_comment = None;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            if bytes[i] == b'#' || bytes[i..].starts_with(b"//") {
                break;
            }
            if bytes[i..].starts_with(b"/*") {
                in_block_comment = Some((line, i + 1));
                i += 2;
                continue;
            }
            if bytes[i] == b'"' {
                let start_col = i + 1;
                i += 1;
                let mut closed = false;
                let mut interp = 0usize;
                while i < bytes.len() {
                    let c = bytes[i];
                    if c == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                        continue;
                    }
                    if bytes[i..].starts_with(b"${") || bytes[i..].starts_with(b"%{") {
                        interp += 1;
                        i += 2;
                        continue;
                    }
                    if interp > 0 && c == b'}' {
                        interp -= 1;
                        i += 1;
                        continue;
                    }
                    i += 1;
                    if interp == 0 && c == b'"' {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return fail(line, start_col, "unterminated string literal `\"`".to_string());
                }
                continue;
            }

            let b = bytes[i];
            match b {
                b'{' | b'(' | b'[' => stack.push((b, line, i + 1)),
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
                                i + 1,
                                format!(
                                    "mismatched `{}` for `{}` opened at line {open_line}",
                                    b as char, open as char
                                ),
                            );
                        }
                        None => {
                            return fail(line, i + 1, format!("unexpected closing `{}`", b as char));
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }

        if in_block_comment.is_none()
            && let Some((marker, indented)) = find_heredoc(raw)
        {
            heredoc = Some((marker, indented, line));
        }
    }

    if let Some((start_line, start_col)) = in_block_comment {
        return fail(
            start_line,
            start_col,
            "unterminated block comment `/*`".to_string(),
        );
    }
    if let Some((marker, _, start_line)) = heredoc {
        return fail(
            start_line,
            1,
            format!("unterminated heredoc `<<{marker}`"),
        );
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
