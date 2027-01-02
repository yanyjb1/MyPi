// The Zig sorter: functions, container types (`struct`/`enum`/`union`/`opaque`), tests, `const`/`var` declarations, and `comptime` blocks.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

pub(crate) const SUFFIXES: &[&str] = &["zig"];

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let stripped = strip(text);
    let clean: Vec<&str> = stripped.lines().collect();
    let mut out = Table::new(raw.len(), &LANGUAGE);

    // Track open brace-delimited declarations: `(start_line, brace_depth_before, kind, header)`.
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
                let open_depth = depth;
                // Push before counting braces on this line so single-line `{ ... }` closes on the same line.
                stack.push((i, open_depth, kind, header));
            } else if matches!(kind, "const" | "var") && line.contains(';') {
                out.span(i, i, Some(kind.to_string()), Some(header));
            } else if matches!(kind, "fn" | "type" | "test" | "comptime") {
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

// The kind of piece this line opens: `fn`, `type`, `test`, `const`, `var`, `comptime`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

fn classify(trimmed: &str, raw_trim: &str) -> Option<(&'static str, String)> {
    let header = header_text(raw_trim);
    let rest = strip_modifiers(trimmed);
    if rest.starts_with("fn ") || rest.starts_with("fn\t") {
        return Some(("fn", header));
    }
    if rest == "test"
        || rest.starts_with("test ")
        || rest.starts_with("test\t")
        || rest.starts_with("test{")
    {
        return Some(("test", header));
    }
    if rest == "comptime" || rest.starts_with("comptime ") || rest.starts_with("comptime{") {
        return Some(("comptime", header));
    }
    if rest.starts_with("const ") || rest.starts_with("const\t") {
        if is_container_decl(rest) {
            return Some(("type", header));
        }
        return Some(("const", header));
    }
    if rest.starts_with("var ") || rest.starts_with("var\t") {
        return Some(("var", header));
    }
    None
}

fn strip_modifiers(mut s: &str) -> &str {
    loop {
        let next = s
            .strip_prefix("pub ")
            .or_else(|| s.strip_prefix("export "))
            .or_else(|| s.strip_prefix("extern "))
            .or_else(|| s.strip_prefix("inline "))
            .or_else(|| s.strip_prefix("noinline "))
            .or_else(|| s.strip_prefix("threadlocal "))
            .map(str::trim_start);
        match next {
            Some(rest) => s = rest,
            None => {
                // Handle `extern "c" fn ...`.
                if let Some(after) = s.strip_prefix("extern \"")
                    && let Some((_, tail)) = after.split_once('"')
                {
                    s = tail.trim_start();
                    continue;
                }
                return s;
            }
        }
    }
}

fn is_container_decl(rest: &str) -> bool {
    let Some((_, rhs)) = rest.split_once('=') else {
        return false;
    };
    let rhs = rhs.trim_start();
    let rhs = rhs
        .strip_prefix("packed ")
        .or_else(|| rhs.strip_prefix("extern "))
        .map_or(rhs, str::trim_start);
    for kw in ["struct", "enum", "union", "opaque"] {
        if let Some(tail) = rhs.strip_prefix(kw)
            && (tail.is_empty()
                || tail.starts_with(|c: char| c.is_whitespace() || c == '(' || c == '{'))
        {
            return true;
        }
    }
    false
}

fn header_text(raw_trim: &str) -> String {
    let head = raw_trim.split('{').next().unwrap_or(raw_trim).trim_end();
    head.trim_end_matches(';').trim_end().to_string()
}

// Blank out Zig comments (`//`), multiline string literals (`\\`), double-quoted strings, and char literals while preserving line count and byte layout of structural characters.
pub(crate) fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i..].starts_with(b"//") || bytes[i..].starts_with(b"\\\\") {
                break;
            }
            if bytes[i] == b'"' || bytes[i] == b'\'' {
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
