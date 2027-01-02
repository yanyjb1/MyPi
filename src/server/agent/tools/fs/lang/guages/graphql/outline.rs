// The GraphQL sorter: schema types, interfaces, inputs, enums, operations, and fragments.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

struct OpenBlock {
    line: usize,
    depth: usize,
    label: &'static str,
    exact: Option<String>,
}

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Table::new(lines.len(), &LANGUAGE);
    let mut stack: Vec<OpenBlock> = Vec::new();
    let mut depth = 0usize;
    let mut in_block_string = false;

    for (idx, raw) in lines.iter().enumerate() {
        let code = strip_comments_and_block_strings(raw, &mut in_block_string);
        let trimmed = code.trim();
        let (opens, closes) = brace_delta(trimmed);

        if depth == 0
            && let Some((label, exact, is_block)) = classify(trimmed)
        {
            if is_block && opens > closes {
                stack.push(OpenBlock {
                    line: idx,
                    depth,
                    label,
                    exact,
                });
            } else {
                out.span(idx, idx, Some(label.to_string()), exact);
            }
        }

        depth = depth.saturating_add(opens);
        let after = depth.saturating_sub(closes);
        while let Some(top) = stack.last() {
            if after <= top.depth {
                let block = stack.pop().unwrap();
                out.span(
                    block.line,
                    idx,
                    Some(block.label.to_string()),
                    block.exact,
                );
            } else {
                break;
            }
        }
        depth = after;
    }

    let last = lines.len().saturating_sub(1);
    while let Some(block) = stack.pop() {
        out.span(block.line, last, Some(block.label.to_string()), block.exact);
    }
    out
}

// The kind of piece this line opens.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

fn classify(trimmed: &str) -> Option<(&'static str, Option<String>, bool)> {
    if trimmed.is_empty() {
        return None;
    }
    let words: Vec<&str> = trimmed
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '@'))
        .filter(|w| !w.is_empty())
        .collect();
    let first = *words.first()?;
    if first == "extend" {
        let second = *words.get(1)?;
        let label = match second {
            "type" => "extend type",
            "interface" => "extend interface",
            "input" => "extend input",
            "enum" => "extend enum",
            "union" => "extend union",
            "scalar" => "extend scalar",
            "schema" => "extend schema",
            _ => return None,
        };
        let exact = words.get(2).map(|s| (*s).to_string());
        return Some((label, exact, trimmed.contains('{')));
    }
    match first {
        "type" => Some(("type", words.get(1).map(|s| (*s).to_string()), true)),
        "interface" => Some(("interface", words.get(1).map(|s| (*s).to_string()), true)),
        "input" => Some(("input", words.get(1).map(|s| (*s).to_string()), true)),
        "enum" => Some(("enum", words.get(1).map(|s| (*s).to_string()), true)),
        "schema" => Some(("schema", None, true)),
        "query" => Some(("query", words.get(1).map(|s| (*s).to_string()), true)),
        "mutation" => Some(("mutation", words.get(1).map(|s| (*s).to_string()), true)),
        "subscription" => Some((
            "subscription",
            words.get(1).map(|s| (*s).to_string()),
            true,
        )),
        "fragment" => Some(("fragment", words.get(1).map(|s| (*s).to_string()), true)),
        "union" => Some(("union", words.get(1).map(|s| (*s).to_string()), false)),
        "scalar" => Some(("scalar", words.get(1).map(|s| (*s).to_string()), false)),
        "directive" => Some(("directive", words.get(1).map(|s| (*s).to_string()), false)),
        _ => None,
    }
}

fn strip_comments_and_block_strings(raw: &str, in_block: &mut bool) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    let mut in_quote = false;

    while i < bytes.len() {
        if *in_block {
            if bytes[i..].starts_with(b"\\\"\"\"") {
                i += 4;
                continue;
            }
            if bytes[i..].starts_with(b"\"\"\"") {
                *in_block = false;
                i += 3;
            } else {
                i += 1;
            }
            continue;
        }
        if in_quote {
            let b = bytes[i];
            out.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                i += 1;
                out.push(bytes[i] as char);
            } else if b == b'"' {
                in_quote = false;
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'#' {
            break;
        }
        if bytes[i..].starts_with(b"\"\"\"") {
            *in_block = true;
            i += 3;
            continue;
        }
        if bytes[i] == b'"' {
            in_quote = true;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn brace_delta(code: &str) -> (usize, usize) {
    let bytes = code.as_bytes();
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut i = 0usize;
    let mut in_quote = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_quote = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_quote = true,
            b'{' => opens += 1,
            b'}' => closes += 1,
            _ => {}
        }
        i += 1;
    }
    (opens, closes)
}
