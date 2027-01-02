// The HCL / Terraform staining: comments, strings, heredocs, keywords, types, functions, and numbers.

use std::path::Path;

use super::outline::find_heredoc;
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, stain_line};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

const KEYWORDS: &[&str] = &[
    "check",
    "data",
    "dynamic",
    "else",
    "endfor",
    "endif",
    "false",
    "for",
    "if",
    "import",
    "in",
    "locals",
    "module",
    "moved",
    "null",
    "output",
    "provider",
    "removed",
    "resource",
    "terraform",
    "true",
    "variable",
];

const TYPES: &[&str] = &[
    "any", "bool", "list", "map", "number", "object", "set", "string", "tuple",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out = Vec::new();
    let mut in_block_comment = false;
    let mut heredoc: Option<(String, bool)> = None;

    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        if let Some((ref marker, indented)) = heredoc {
            let n = raw.chars().count();
            let candidate = if indented { raw.trim() } else { raw.trim_end() };
            if candidate == marker {
                out.extend(stain_line(line, raw, vec![(0, n, Ink::Keyword)]));
                heredoc = None;
            } else {
                out.extend(stain_line(line, raw, vec![(0, n, Ink::String)]));
            }
            continue;
        }
        let marks = scan_line(raw, &mut in_block_comment);
        out.extend(stain_line(line, raw, marks));
        if !in_block_comment
            && let Some(marker) = find_heredoc(raw)
        {
            heredoc = Some(marker);
        }
    }
    out
}

fn scan_line(raw: &str, in_block: &mut bool) -> Vec<(usize, usize, Ink)> {
    let chars: Vec<char> = raw.chars().collect();
    let n = chars.len();
    let mut marks = Vec::new();
    let mut i = 0usize;

    while i < n {
        if *in_block {
            let start = i;
            while i < n {
                if chars[i] == '*' && i + 1 < n && chars[i + 1] == '/' {
                    i += 2;
                    *in_block = false;
                    break;
                }
                i += 1;
            }
            marks.push((start, i, Ink::Comment));
            continue;
        }

        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' || (ch == '/' && i + 1 < n && chars[i + 1] == '/') {
            marks.push((i, n, Ink::Comment));
            break;
        }
        if ch == '/' && i + 1 < n && chars[i + 1] == '*' {
            let start = i;
            i += 2;
            *in_block = true;
            while i < n {
                if chars[i] == '*' && i + 1 < n && chars[i + 1] == '/' {
                    i += 2;
                    *in_block = false;
                    break;
                }
                i += 1;
            }
            marks.push((start, i, Ink::Comment));
            continue;
        }
        if ch == '"' {
            let start = i;
            i += 1;
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                let c = chars[i];
                i += 1;
                if c == '"' {
                    break;
                }
            }
            marks.push((start, i, Ink::String));
            continue;
        }
        if ch.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_')) {
                i += 1;
            }
            marks.push((start, i, Ink::Number));
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '-') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if KEYWORDS.contains(&word.as_str()) {
                marks.push((start, i, Ink::Keyword));
            } else if TYPES.contains(&word.as_str()) {
                marks.push((start, i, Ink::Type));
            } else if i < n && chars[i] == '(' {
                marks.push((start, i, Ink::Function));
            }
            continue;
        }
        if matches!(ch, '=' | '!' | '<' | '>' | '+' | '-' | '*' | '/' | '%' | '?' | '&' | '|') {
            marks.push((i, i + 1, Ink::Operator));
            i += 1;
            continue;
        }
        if matches!(ch, '{' | '}' | '(' | ')' | '[' | ']' | ':' | ',' | '.') {
            marks.push((i, i + 1, Ink::Punctuation));
            i += 1;
            continue;
        }
        i += 1;
    }
    marks
}
