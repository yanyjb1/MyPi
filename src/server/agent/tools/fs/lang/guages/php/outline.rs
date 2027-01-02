// The PHP 8+ sorter: namespaces, classes, interfaces, traits, enums, functions/methods, and constants.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

pub(crate) const SUFFIXES: &[&str] = &["php"];

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let stripped = strip(text);
    let clean: Vec<&str> = stripped.lines().collect();
    let mut out = Table::new(raw.len(), &LANGUAGE);

    let mut pending: Option<(usize, usize, &'static str, String)> = None;
    let mut stack: Vec<(usize, usize, &'static str, String)> = Vec::new();
    let mut depth = 0usize;

    for i in 0..raw.len() {
        let line = clean.get(i).copied().unwrap_or("");
        let trimmed = line.trim();
        let raw_trim = raw[i].trim();

        if pending.is_none()
            && !trimmed.is_empty()
            && let Some((kind, header)) = classify(trimmed, raw_trim)
        {
            if line.contains('{') {
                stack.push((i, depth, kind, header));
            } else if line.contains(';') {
                out.span(i, i, Some(kind.to_string()), Some(header));
            } else if matches!(kind, "class" | "interface" | "trait" | "enum" | "fn" | "namespace") {
                pending = Some((i, depth, kind, header));
            }
        }

        for ch in line.chars() {
            match ch {
                '{' => {
                    if let Some((start, open_depth, kind, header)) = pending.take() {
                        stack.push((start, open_depth, kind, header));
                    }
                    depth += 1;
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    while let Some((_, open_depth, _, _)) = stack.last() {
                        if *open_depth == depth {
                            let (start, _, kind, header) = stack.pop().unwrap();
                            out.span(start, i, Some(kind.to_string()), Some(header));
                        } else {
                            break;
                        }
                    }
                }
                ';' => {
                    if let Some((start, open_depth, kind, header)) = pending.as_ref()
                        && *open_depth == depth
                    {
                        let (start, kind, header) = (*start, *kind, header.clone());
                        pending = None;
                        out.span(start, i, Some(kind.to_string()), Some(header));
                    }
                }
                _ => {}
            }
        }
    }

    out
}

// The kind of piece this line opens: `namespace`, `class`, `interface`, `trait`, `enum`, `fn`, `const`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

fn classify(trimmed: &str, raw_trim: &str) -> Option<(&'static str, String)> {
    let header = header_text(raw_trim);
    let rest = strip_modifiers(trimmed);
    if has_kw(rest, "namespace") {
        return Some(("namespace", header));
    }
    if has_kw(rest, "class") {
        return Some(("class", header));
    }
    if has_kw(rest, "interface") {
        return Some(("interface", header));
    }
    if has_kw(rest, "trait") {
        return Some(("trait", header));
    }
    if has_kw(rest, "enum") {
        return Some(("enum", header));
    }
    if has_kw(rest, "function") {
        return Some(("fn", header));
    }
    if has_kw(rest, "const") {
        return Some(("const", header));
    }
    None
}

fn has_kw(s: &str, kw: &str) -> bool {
    s.strip_prefix(kw)
        .is_some_and(|rest| rest.starts_with(char::is_whitespace) || rest.starts_with('&'))
}

pub(super) fn strip_modifiers(mut s: &str) -> &str {
    loop {
        let next = [
            "public ",
            "protected ",
            "private ",
            "static ",
            "final ",
            "abstract ",
            "readonly ",
        ]
        .iter()
        .find_map(|prefix| s.strip_prefix(prefix))
        .map(str::trim_start);
        match next {
            Some(rest) => s = rest,
            None => return s,
        }
    }
}

fn header_text(raw_trim: &str) -> String {
    let head = raw_trim.split('{').next().unwrap_or(raw_trim).trim_end();
    head.trim_end_matches(';').trim_end().to_string()
}

// Blank out PHP comments (`//`, `#` except `#[`, `/* ... */`), strings, and heredoc/nowdoc bodies while preserving line count and brace positions.
pub(crate) fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_block_comment = false;
    let mut heredoc: Option<String> = None;

    for line in text.lines() {
        if let Some(ref marker) = heredoc {
            let trimmed = line.trim_start();
            if trimmed == marker
                || trimmed
                    .strip_prefix(marker.as_str())
                    .is_some_and(|r| r.starts_with([';', ',', ')', ']']))
            {
                heredoc = None;
            }
            out.push('\n');
            continue;
        }

        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if in_block_comment {
                if bytes[i..].starts_with(b"*/") {
                    in_block_comment = false;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            if bytes[i..].starts_with(b"//") {
                break;
            }
            if bytes[i] == b'#' && bytes.get(i + 1) != Some(&b'[') {
                break;
            }
            if bytes[i..].starts_with(b"/*") {
                in_block_comment = true;
                i += 2;
                continue;
            }
            if bytes[i..].starts_with(b"<<<") {
                if let Some(label) = heredoc_label(&line[i + 3..]) {
                    heredoc = Some(label);
                    break;
                }
            }
            if bytes[i] == b'\'' || bytes[i] == b'"' {
                let quote = bytes[i];
                out.push(' ');
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                        continue;
                    }
                    let done = bytes[i] == quote;
                    i += 1;
                    if done {
                        break;
                    }
                }
                continue;
            }
            let ch = line[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out.push('\n');
    }
    out
}

pub(super) fn heredoc_label(rest: &str) -> Option<String> {
    let trimmed = rest.trim();
    let label = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .unwrap_or(trimmed);
    let ok = !label.is_empty()
        && label
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    ok.then(|| label.to_string())
}
