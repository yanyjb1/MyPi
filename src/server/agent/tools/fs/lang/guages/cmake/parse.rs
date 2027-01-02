// Zero-dependency CMake syntax gate: checks balanced parentheses, quotes, bracket comments, and control blocks.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Whether one CMake file passes the built-in syntax gate.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

fn judge(text: &str) -> Outcome {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut paren_stack: Vec<(usize, usize)> = Vec::new();
    let mut blocks: Vec<(&'static str, usize)> = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'#' {
            if let Some(eq) = bracket_open_at(bytes, i + 1) {
                let start_line = line;
                let start_col = col;
                let adv = 2 + eq + 1;
                i += adv;
                col += adv;
                if !skip_bracket_close(bytes, &mut i, &mut line, &mut col, eq) {
                    return fail(
                        start_line,
                        start_col,
                        "unterminated bracket comment `#[[...]]`".to_string(),
                    );
                }
                continue;
            }
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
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
                if c == b'\\' && i + 1 < bytes.len() {
                    if bytes[i + 1] == b'\n' {
                        line += 1;
                        col = 1;
                    } else {
                        col += 2;
                    }
                    i += 2;
                    continue;
                }
                if c == b'\n' {
                    line += 1;
                    col = 1;
                    i += 1;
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

        if !paren_stack.is_empty() && b == b'[' {
            if let Some(eq) = bracket_open_at(bytes, i) {
                let start_line = line;
                let start_col = col;
                let adv = 1 + eq + 1;
                i += adv;
                col += adv;
                if !skip_bracket_close(bytes, &mut i, &mut line, &mut col, eq) {
                    return fail(
                        start_line,
                        start_col,
                        "unterminated bracket argument `[[...]]`".to_string(),
                    );
                }
                continue;
            }
        }

        if paren_stack.is_empty() && (b.is_ascii_alphabetic() || b == b'_') {
            let start = i;
            let start_line = line;
            let start_col = col;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
                col += 1;
            }
            let word = &text[start..i];
            let mut look = i;
            while look < bytes.len() && matches!(bytes[look], b' ' | b'\t') {
                look += 1;
            }
            if bytes.get(look) == Some(&b'(') {
                if let Err(err) = check_block_keyword(word, start_line, start_col, &mut blocks) {
                    return err;
                }
            }
            continue;
        }

        match b {
            b'(' => paren_stack.push((line, col)),
            b')' => {
                if paren_stack.pop().is_none() {
                    return fail(line, col, "unexpected closing `)`".to_string());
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

    if let Some((open_line, open_col)) = paren_stack.pop() {
        return fail(open_line, open_col, "unclosed `(`".to_string());
    }
    if let Some((kind, open_line)) = blocks.pop() {
        return fail(
            open_line,
            1,
            format!("unclosed `{kind}(...)` block (missing `end{kind}()`)"),
        );
    }
    Outcome::Parsed
}

fn check_block_keyword(
    word: &str,
    line: usize,
    col: usize,
    blocks: &mut Vec<(&'static str, usize)>,
) -> Result<(), Outcome> {
    let lower = word.to_ascii_lowercase();
    match lower.as_str() {
        "if" => blocks.push(("if", line)),
        "foreach" => blocks.push(("foreach", line)),
        "while" => blocks.push(("while", line)),
        "function" => blocks.push(("function", line)),
        "macro" => blocks.push(("macro", line)),
        "block" => blocks.push(("block", line)),
        "else" | "elseif" => {
            if !matches!(blocks.last(), Some(("if", _))) {
                return Err(fail(
                    line,
                    col,
                    format!("`{lower}()` without a matching `if()`"),
                ));
            }
        }
        "endif" | "endforeach" | "endwhile" | "endfunction" | "endmacro" | "endblock" => {
            let want = match lower.as_str() {
                "endif" => "if",
                "endforeach" => "foreach",
                "endwhile" => "while",
                "endfunction" => "function",
                "endmacro" => "macro",
                _ => "block",
            };
            match blocks.pop() {
                Some((kind, _)) if kind == want => {}
                Some((kind, open_line)) => {
                    return Err(fail(
                        line,
                        col,
                        format!("`{lower}()` does not match `{kind}()` opened at line {open_line}"),
                    ));
                }
                None => {
                    return Err(fail(
                        line,
                        col,
                        format!("unexpected `{lower}()` without matching `{want}()`"),
                    ));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn bracket_open_at(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut j = start + 1;
    let mut eq = 0usize;
    while j < bytes.len() && bytes[j] == b'=' {
        eq += 1;
        j += 1;
    }
    (bytes.get(j) == Some(&b'[')).then_some(eq)
}

fn skip_bracket_close(
    bytes: &[u8],
    i: &mut usize,
    line: &mut usize,
    col: &mut usize,
    eq: usize,
) -> bool {
    while *i < bytes.len() {
        if bytes[*i] == b']' {
            let mut j = *i + 1;
            let mut matched = 0usize;
            while matched < eq && j < bytes.len() && bytes[j] == b'=' {
                matched += 1;
                j += 1;
            }
            if matched == eq && bytes.get(j) == Some(&b']') {
                let adv = 2 + eq;
                *i += adv;
                *col += adv;
                return true;
            }
        }
        if bytes[*i] == b'\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        *i += 1;
    }
    false
}

fn fail(line: usize, column: usize, message: String) -> Outcome {
    Outcome::Unparsed(Unparsed {
        line: Some(line),
        column: Some(column),
        message,
    })
}
