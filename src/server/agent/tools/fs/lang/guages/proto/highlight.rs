// The Protocol Buffers staining: comments, strings, numbers, keywords, scalar and message types.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, stain_line};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

const KEYWORDS: &[&str] = &[
    "edition",
    "enum",
    "extend",
    "extensions",
    "false",
    "group",
    "import",
    "map",
    "max",
    "message",
    "oneof",
    "option",
    "optional",
    "package",
    "public",
    "repeated",
    "required",
    "reserved",
    "returns",
    "rpc",
    "service",
    "stream",
    "syntax",
    "to",
    "true",
    "weak",
];

const SCALARS: &[&str] = &[
    "bool",
    "bytes",
    "double",
    "fixed32",
    "fixed64",
    "float",
    "int32",
    "int64",
    "sfixed32",
    "sfixed64",
    "sint32",
    "sint64",
    "string",
    "uint32",
    "uint64",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out = Vec::new();
    let mut in_block = false;
    for (idx, raw) in text.lines().enumerate() {
        let marks = scan_line(raw, &mut in_block);
        out.extend(stain_line(idx + 1, raw, marks));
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
        if ch == '/' && i + 1 < n && chars[i + 1] == '/' {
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
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                let c = chars[i];
                i += 1;
                if c == quote {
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
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if KEYWORDS.contains(&word.as_str()) {
                marks.push((start, i, Ink::Keyword));
            } else if SCALARS.contains(&word.as_str())
                || word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            {
                marks.push((start, i, Ink::Type));
            }
            continue;
        }
        if matches!(ch, '=' | '<' | '>' | '-') {
            marks.push((i, i + 1, Ink::Operator));
            i += 1;
            continue;
        }
        if matches!(ch, '{' | '}' | '(' | ')' | '[' | ']' | ';' | ',' | '.') {
            marks.push((i, i + 1, Ink::Punctuation));
            i += 1;
            continue;
        }
        i += 1;
    }
    marks
}
