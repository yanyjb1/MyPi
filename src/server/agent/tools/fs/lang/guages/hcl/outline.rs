// The HCL / Terraform sorter: resource, data, module, variable, output, locals, provider, terraform, and nested blocks.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

struct OpenBlock {
    line: usize,
    depth: usize,
    label: String,
    exact: Option<String>,
}

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Table::new(lines.len(), &LANGUAGE);
    let mut stack: Vec<OpenBlock> = Vec::new();
    let mut depth = 0usize;
    let mut in_block_comment = false;
    let mut heredoc: Option<(String, bool)> = None;

    for (idx, raw) in lines.iter().enumerate() {
        if let Some((ref marker, indented)) = heredoc {
            let candidate = if indented { raw.trim() } else { raw.trim_end() };
            if candidate == marker {
                heredoc = None;
            }
            continue;
        }

        let code = strip_comments(raw, &mut in_block_comment);
        let trimmed = code.trim();
        let (opens, closes) = brace_delta(trimmed);

        if opens > closes
            && let Some((label, exact)) = block_header(trimmed)
        {
            stack.push(OpenBlock {
                line: idx,
                depth,
                label,
                exact,
            });
        }

        depth = depth.saturating_add(opens);
        let after = depth.saturating_sub(closes);
        while let Some(top) = stack.last() {
            if after <= top.depth {
                let block = stack.pop().unwrap();
                out.span(block.line, idx, Some(block.label), block.exact);
            } else {
                break;
            }
        }
        depth = after;

        if let Some(marker) = find_heredoc(trimmed) {
            heredoc = Some(marker);
        }
    }

    let last = lines.len().saturating_sub(1);
    while let Some(block) = stack.pop() {
        out.span(block.line, last, Some(block.label), block.exact);
    }
    out
}

// The kind of piece this line opens.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

fn block_header(trimmed: &str) -> Option<(String, Option<String>)> {
    let brace = trimmed.find('{')?;
    let head = trimmed[..brace].trim();
    if head.is_empty() || head.contains('=') {
        return None;
    }
    let mut parts = head.split_whitespace();
    let kind = parts.next()?;
    if !kind
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    let rest = head[kind.len()..].trim();
    let labels = extract_labels(rest);
    let exact = (!labels.is_empty()).then(|| labels.join("."));
    Some((kind.to_string(), exact))
}

fn extract_labels(rest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = rest.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'"' {
            let start = i + 1;
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                i += 1;
            }
            if i > start {
                out.push(rest[start..i].to_string());
            }
            if i < bytes.len() {
                i += 1;
            }
        } else {
            let start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            out.push(rest[start..i].to_string());
        }
    }
    out
}

pub(crate) fn find_heredoc(code: &str) -> Option<(String, bool)> {
    let bytes = code.as_bytes();
    let mut i = 0usize;
    let mut in_quote = false;
    while i + 2 < bytes.len() {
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
        if b == b'"' {
            in_quote = true;
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"<<") {
            let mut j = i + 2;
            let indented = if bytes.get(j) == Some(&b'-') {
                j += 1;
                true
            } else {
                false
            };
            let rest = &code[j..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(rest.len());
            let marker = &rest[..end];
            if !marker.is_empty()
                && marker
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && rest[end..].trim().is_empty()
            {
                return Some((marker.to_string(), indented));
            }
        }
        i += 1;
    }
    None
}

fn strip_comments(raw: &str, in_block: &mut bool) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    let mut in_quote = false;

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
        if bytes[i] == b'#' || bytes[i..].starts_with(b"//") {
            break;
        }
        if bytes[i..].starts_with(b"/*") {
            *in_block = true;
            i += 2;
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
