// The CMake sorter: functions, macros, control blocks, and key project/target commands.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

struct OpenBlock {
    line: usize,
    kind: &'static str,
    exact: Option<String>,
}

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Table::new(lines.len(), &LANGUAGE);
    let mut blocks: Vec<OpenBlock> = Vec::new();
    let mut bracket_comment_eq: Option<usize> = None;

    let mut i = 0usize;
    while i < lines.len() {
        let raw = lines[i];
        if let Some(eq) = bracket_comment_eq {
            if has_bracket_close(raw, eq) {
                bracket_comment_eq = None;
            }
            i += 1;
            continue;
        }
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if let Some(eq) = starts_bracket_comment(trimmed) {
            if !has_bracket_close(&trimmed[2 + eq + 1..], eq) {
                bracket_comment_eq = Some(eq);
            }
            i += 1;
            continue;
        }
        if trimmed.starts_with('#') {
            i += 1;
            continue;
        }

        let Some((cmd, rest)) = command_head(trimmed) else {
            i += 1;
            continue;
        };
        let lower = cmd.to_ascii_lowercase();
        let end = find_call_end(&lines, i);
        let arg = first_arg(rest);

        match lower.as_str() {
            "function" | "macro" | "if" | "foreach" | "while" | "block" => {
                let kind: &'static str = match lower.as_str() {
                    "function" => "function",
                    "macro" => "macro",
                    "if" => "if",
                    "foreach" => "foreach",
                    "while" => "while",
                    _ => "block",
                };
                blocks.push(OpenBlock {
                    line: i,
                    kind,
                    exact: arg,
                });
            }
            "endfunction" | "endmacro" | "endif" | "endforeach" | "endwhile" | "endblock" => {
                let want = match lower.as_str() {
                    "endfunction" => "function",
                    "endmacro" => "macro",
                    "endif" => "if",
                    "endforeach" => "foreach",
                    "endwhile" => "while",
                    _ => "block",
                };
                if let Some(pos) = blocks.iter().rposition(|b| b.kind == want) {
                    let block = blocks.remove(pos);
                    out.span(block.line, end, Some(block.kind.to_string()), block.exact);
                }
            }
            "project"
            | "cmake_minimum_required"
            | "add_executable"
            | "add_library"
            | "add_subdirectory"
            | "find_package"
            | "install"
            | "option" => {
                out.span(i, end, Some(lower), arg);
            }
            _ if lower.starts_with("target_") || (end > i && lower == "set") => {
                out.span(i, end, Some(lower), arg);
            }
            _ => {}
        }

        i = end + 1;
    }

    let last = lines.len().saturating_sub(1);
    while let Some(block) = blocks.pop() {
        out.span(block.line, last, Some(block.kind.to_string()), block.exact);
    }
    out
}

// The kind of piece this line opens.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

fn command_head(trimmed: &str) -> Option<(&str, &str)> {
    let paren = trimmed.find('(')?;
    let cmd = trimmed[..paren].trim_end();
    if cmd.is_empty()
        || !cmd
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    Some((cmd, &trimmed[paren + 1..]))
}

fn first_arg(rest: &str) -> Option<String> {
    let s = rest.trim_start();
    if s.is_empty() || s.starts_with(')') || s.starts_with('#') {
        return None;
    }
    if let Some(inner) = s.strip_prefix('"') {
        let end = inner.find('"').unwrap_or(inner.len());
        return (!inner[..end].is_empty()).then(|| inner[..end].to_string());
    }
    let end = s
        .find(|c: char| c.is_whitespace() || c == ')' || c == '#')
        .unwrap_or(s.len());
    (end > 0).then(|| s[..end].to_string())
}

fn find_call_end(lines: &[&str], start: usize) -> usize {
    let mut depth = 0i32;
    let mut in_quote = false;
    for (offset, raw) in lines[start..].iter().enumerate() {
        let bytes = raw.as_bytes();
        let mut j = 0usize;
        while j < bytes.len() {
            let b = bytes[j];
            if in_quote {
                if b == b'\\' && j + 1 < bytes.len() {
                    j += 2;
                    continue;
                }
                if b == b'"' {
                    in_quote = false;
                }
                j += 1;
                continue;
            }
            if b == b'#' {
                break;
            }
            match b {
                b'"' => in_quote = true,
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth <= 0 {
                        return start + offset;
                    }
                }
                _ => {}
            }
            j += 1;
        }
    }
    start
}

pub(crate) fn starts_bracket_comment(s: &str) -> Option<usize> {
    let rest = s.strip_prefix("#[")?;
    let eq = rest.bytes().take_while(|&b| b == b'=').count();
    rest.as_bytes().get(eq).copied().filter(|&b| b == b'[').map(|_| eq)
}

pub(crate) fn has_bracket_close(s: &str, eq: usize) -> bool {
    let mut pat = String::with_capacity(eq + 2);
    pat.push(']');
    for _ in 0..eq {
        pat.push('=');
    }
    pat.push(']');
    s.contains(&pat)
}
