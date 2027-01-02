// Zero-dependency Makefile syntax gate: checks conditional and `define` pairing and catches space-indented recipe lines.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

const DIRECTIVES: &[&str] = &[
    "define",
    "else",
    "endef",
    "endif",
    "export",
    "ifdef",
    "ifeq",
    "ifndef",
    "ifneq",
    "include",
    "-include",
    "override",
    "private",
    "sinclude",
    "undefine",
    "unexport",
    "vpath",
];

// Whether one Makefile passes the built-in syntax gate.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

// Whether a trimmed line starts with a Make directive keyword.
pub(crate) fn is_directive(trimmed: &str) -> bool {
    let word = trimmed
        .split(|c: char| c.is_whitespace() || c == '(')
        .next()
        .unwrap_or("");
    DIRECTIVES.contains(&word)
}

// Whether a line is a Make variable assignment (`=`, `:=`, `::=`, `?=`, `+=`, `!=`).
pub(crate) fn is_assignment(raw: &str) -> bool {
    let trimmed = raw.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || raw.starts_with('\t') {
        return false;
    }
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    let mut paren = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'$' if matches!(bytes.get(i + 1), Some(b'(' | b'{')) => {
                paren += 1;
                i += 2;
                continue;
            }
            b')' | b'}' if paren > 0 => {
                paren -= 1;
            }
            b'#' if paren == 0 => return false,
            b':' if paren == 0 => {
                return matches!(bytes.get(i + 1), Some(b'='))
                    || bytes[i..].starts_with(b"::=");
            }
            b'=' if paren == 0 => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

// Extract the primary target name before an unescaped `:` on a non-assignment rule line.
pub(crate) fn target_name(raw: &str) -> Option<String> {
    if raw.starts_with('\t') || raw.starts_with(' ') {
        return None;
    }
    let trimmed = raw.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || is_directive(trimmed) {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    let mut paren = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'$' if matches!(bytes.get(i + 1), Some(b'(' | b'{')) => {
                paren += 1;
                i += 2;
                continue;
            }
            b')' | b'}' if paren > 0 => paren -= 1,
            b'#' if paren == 0 => return None,
            b'=' if paren == 0 => return None,
            b':' if paren == 0 => {
                if bytes.get(i + 1) == Some(&b'=') || bytes[i..].starts_with(b"::=") {
                    return None;
                }
                let head = trimmed[..i].trim();
                return (!head.is_empty()).then(|| head.to_string());
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn judge(text: &str) -> Outcome {
    let mut cond_stack: Vec<usize> = Vec::new();
    let mut define_open: Option<usize> = None;
    let mut in_rule = false;
    let mut continued = false;

    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        let trimmed = raw.trim();
        let ends_cont = raw.trim_end_matches('\r').ends_with('\\');

        if define_open.is_some() {
            if trimmed == "endef" {
                define_open = None;
            }
            continued = ends_cont;
            continue;
        }

        if continued {
            continued = ends_cont;
            continue;
        }

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if raw.starts_with('\t') {
            continued = ends_cont;
            continue;
        }

        let first = trimmed
            .split(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or("");
        match first {
            "ifeq" | "ifneq" | "ifdef" | "ifndef" => {
                cond_stack.push(line);
                continued = ends_cont;
                continue;
            }
            "else" => {
                if cond_stack.is_empty() {
                    return fail(line, "unexpected `else` without matching conditional".to_string());
                }
                continued = ends_cont;
                continue;
            }
            "endif" => {
                if cond_stack.pop().is_none() {
                    return fail(line, "unexpected `endif` without matching conditional".to_string());
                }
                continued = ends_cont;
                continue;
            }
            "define" => {
                define_open = Some(line);
                in_rule = false;
                continued = false;
                continue;
            }
            "endef" => {
                return fail(line, "unexpected `endef` without matching `define`".to_string());
            }
            _ => {}
        }

        if is_directive(trimmed) {
            in_rule = false;
            continued = ends_cont;
            continue;
        }

        if is_assignment(raw) {
            in_rule = false;
            continued = ends_cont;
            continue;
        }

        if target_name(raw).is_some() {
            in_rule = true;
            continued = ends_cont;
            continue;
        }

        if in_rule && raw.starts_with(' ') {
            return fail(
                line,
                "missing separator: recipe line starts with spaces instead of a tab".to_string(),
            );
        }

        in_rule = false;
        continued = ends_cont;
    }

    if let Some(open) = define_open {
        return fail(open, "unclosed `define` block (missing `endef`)".to_string());
    }
    if let Some(open) = cond_stack.pop() {
        return fail(open, "unclosed conditional block (missing `endif`)".to_string());
    }
    Outcome::Parsed
}

fn fail(line: usize, message: String) -> Outcome {
    Outcome::Unparsed(Unparsed {
        line: Some(line),
        column: Some(1),
        message,
    })
}
