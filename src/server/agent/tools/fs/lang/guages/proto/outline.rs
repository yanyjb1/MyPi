// The Protocol Buffers sorter: messages, services, enums, oneofs, extends, and rpc declarations.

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
    let mut in_block_comment = false;

    for (idx, raw) in lines.iter().enumerate() {
        let code = strip_comments(raw, &mut in_block_comment);
        let trimmed = code.trim();
        let (opens, closes) = brace_delta(trimmed);

        if let Some((label, exact, is_block)) = classify(trimmed) {
            if is_block {
                if opens > closes {
                    stack.push(OpenBlock {
                        line: idx,
                        depth,
                        label,
                        exact,
                    });
                } else {
                    out.span(idx, idx, Some(label.to_string()), exact);
                }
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
    let first = first_word(trimmed)?;
    match first {
        "message" => Some(("message", second_ident(trimmed), true)),
        "service" => Some(("service", second_ident(trimmed), true)),
        "enum" => Some(("enum", second_ident(trimmed), true)),
        "oneof" => Some(("oneof", second_ident(trimmed), true)),
        "extend" => Some(("extend", second_ident(trimmed), true)),
        "rpc" => {
            let is_block = trimmed.contains('{');
            Some(("rpc", second_ident(trimmed), is_block))
        }
        "package" => Some(("package", rest_until_semi(trimmed, "package"), false)),
        "syntax" => Some(("syntax", rest_until_semi(trimmed, "syntax"), false)),
        "edition" => Some(("edition", rest_until_semi(trimmed, "edition"), false)),
        _ => None,
    }
}

fn first_word(s: &str) -> Option<&str> {
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(s.len());
    (end > 0).then_some(&s[..end])
}

fn second_ident(s: &str) -> Option<String> {
    let after = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map(|n| s[n..].trim_start())?;
    let end = after
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .unwrap_or(after.len());
    (end > 0).then(|| after[..end].to_string())
}

fn rest_until_semi(s: &str, kw: &str) -> Option<String> {
    let rest = s.strip_prefix(kw)?.trim().trim_end_matches(';').trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

fn strip_comments(raw: &str, in_block: &mut bool) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    let mut in_quote: Option<u8> = None;

    while i < bytes.len() {
        if *in_block {
            if bytes[i..].starts_with(b"*/") {
                *in_block = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some(q) = in_quote {
            let b = bytes[i];
            out.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                i += 1;
                out.push(bytes[i] as char);
            } else if b == q {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"//") {
            break;
        }
        if bytes[i..].starts_with(b"/*") {
            *in_block = true;
            i += 2;
            continue;
        }
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            in_quote = Some(b);
        }
        out.push(b as char);
        i += 1;
    }
    out
}

fn brace_delta(code: &str) -> (usize, usize) {
    let bytes = code.as_bytes();
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut i = 0usize;
    let mut in_quote: Option<u8> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => in_quote = Some(b),
            b'{' => opens += 1,
            b'}' => closes += 1,
            _ => {}
        }
        i += 1;
    }
    (opens, closes)
}
