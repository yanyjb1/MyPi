// The Ruby sorter: `module`, `class`, and `def` spans paired against `end`, while tracking inner `if`/`unless`/`while`/`until`/`case`/`for`/`begin`/`do` blocks.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

pub(crate) const SUFFIXES: &[&str] = &["rb", "rake", "gemspec", "ru"];

struct OpenBlock {
    start: usize,
    kind: Option<&'static str>,
    header: String,
}

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let stripped = strip(text);
    let clean: Vec<&str> = stripped.lines().collect();
    let mut out = Table::new(raw.len(), &LANGUAGE);
    let mut stack: Vec<OpenBlock> = Vec::new();

    for i in 0..raw.len() {
        let line = clean.get(i).copied().unwrap_or("");
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let raw_trim = raw[i].trim();

        // Check single-line endless method `def foo(...) = expr`.
        if is_endless_def(trimmed) {
            out.span(i, i, Some("def".to_string()), Some(raw_trim.to_string()));
            continue;
        }

        let words = words_of(trimmed);
        if words.is_empty() {
            continue;
        }

        // First word of the line (or right after `=`) can open a block.
        let head = words[0];
        if let Some(kind) = match head {
            "module" => Some("module"),
            "class" => Some("class"),
            "def" => Some("def"),
            _ => None,
        } {
            stack.push(OpenBlock {
                start: i,
                kind: Some(kind),
                header: raw_trim.to_string(),
            });
            // Handle one-liner `def foo; 1; end`.
            if words.last() == Some(&"end") && words.len() > 1 {
                close_one(&mut stack, &mut out, i);
            }
            continue;
        }
        if matches!(head, "if" | "unless" | "while" | "until" | "case" | "for" | "begin") {
            stack.push(OpenBlock {
                start: i,
                kind: None,
                header: String::new(),
            });
            if words.last() == Some(&"end") && words.len() > 1 {
                close_one(&mut stack, &mut out, i);
            }
            continue;
        }

        // Assignment RHS block opener (`x = if ...`, `x = case ...`, `x = begin`).
        if let Some(after_eq) = trimmed.split_once('=').and_then(|(lhs, rhs)| {
            (!lhs.ends_with(['=', '!', '<', '>']) && !rhs.starts_with(['=', '>']))
                .then_some(rhs.trim_start())
        }) {
            let rhs_word = words_of(after_eq).into_iter().next().unwrap_or("");
            if matches!(rhs_word, "if" | "unless" | "case" | "begin") {
                stack.push(OpenBlock {
                    start: i,
                    kind: None,
                    header: String::new(),
                });
                if words.last() == Some(&"end") {
                    close_one(&mut stack, &mut out, i);
                }
                continue;
            }
        }

        // `do` block opener (e.g. `items.each do |x|` or `task :build do`).
        let opens_do = words.contains(&"do");
        let closes_end = words.iter().filter(|&&w| w == "end").count();
        if opens_do {
            stack.push(OpenBlock {
                start: i,
                kind: None,
                header: String::new(),
            });
        }
        for _ in 0..closes_end {
            close_one(&mut stack, &mut out, i);
        }
    }

    out
}

fn close_one(stack: &mut Vec<OpenBlock>, out: &mut Table, end_line: usize) {
    if let Some(open) = stack.pop()
        && let Some(kind) = open.kind
    {
        out.span(open.start, end_line, Some(kind.to_string()), Some(open.header));
    }
}

// The kind of piece this line opens: `module`, `class`, or `def`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

fn is_endless_def(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix("def ") else {
        return false;
    };
    // Skip method names ending in `=` like `def foo=(val)`.
    let after_name = rest
        .trim_start()
        .trim_start_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '?' | '!' | '='));
    let after_params = if let Some(after_lparen) = after_name.trim_start().strip_prefix('(') {
        match after_lparen.find(')') {
            Some(pos) => &after_lparen[pos + 1..],
            None => return false,
        }
    } else {
        after_name
    };
    let tail = after_params.trim_start();
    tail.starts_with('=') && !tail.starts_with("==") && !tail.starts_with("=>")
}

fn words_of(trimmed: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = trimmed[i..].chars().next().unwrap();
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            let prev = if start > 0 { bytes[start - 1] } else { b' ' };
            while i < bytes.len() {
                let c = trimmed[i..].chars().next().unwrap();
                if c.is_ascii_alphanumeric() || matches!(c, '_' | '?' | '!') {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            // Ignore symbols (`:end`), method calls (`.end`), and instance/global vars (`@end`, `$end`).
            if !matches!(prev, b':' | b'.' | b'@' | b'$') {
                out.push(&trimmed[start..i]);
            }
        } else {
            i += ch.len_utf8();
        }
    }
    out
}

// Blank out Ruby comments (`#`, `=begin ... =end`), strings, and heredocs while preserving line count.
fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_doc = false;
    let mut heredoc: Option<(String, bool)> = None;

    for line in text.lines() {
        if in_doc {
            if line.starts_with("=end") {
                in_doc = false;
            }
            out.push('\n');
            continue;
        }
        if let Some((ref marker, indented)) = heredoc {
            let candidate = if indented { line.trim_start() } else { line };
            if candidate.trim_end() == marker {
                heredoc = None;
            }
            out.push('\n');
            continue;
        }
        if line.starts_with("=begin") {
            in_doc = true;
            out.push('\n');
            continue;
        }

        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'#' {
                break;
            }
            if bytes[i..].starts_with(b"<<") {
                if let Some((label, indented, consumed)) = heredoc_label(&line[i + 2..]) {
                    heredoc = Some((label, indented));
                    i += 2 + consumed;
                    continue;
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

pub(super) fn heredoc_label(rest: &str) -> Option<(String, bool, usize)> {
    let mut idx = 0usize;
    let indented = match rest.as_bytes().first() {
        Some(b'-' | b'~') => {
            idx = 1;
            true
        }
        _ => false,
    };
    let tail = &rest[idx..];
    let (label, span) = if let Some(after) = tail.strip_prefix('\'') {
        let end = after.find('\'')?;
        (&after[..end], end + 2)
    } else if let Some(after) = tail.strip_prefix('"') {
        let end = after.find('"')?;
        (&after[..end], end + 2)
    } else {
        let end = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(tail.len());
        (&tail[..end], end)
    };
    let ok = !label.is_empty()
        && label
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase() || c == '_')
        && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    ok.then(|| (label.to_string(), indented, idx + span))
}
