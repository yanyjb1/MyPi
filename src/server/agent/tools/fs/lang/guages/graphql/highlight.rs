// The GraphQL staining: comments, block/inline strings, directives, variables, keywords, and types.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, stain_line};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

const KEYWORDS: &[&str] = &[
    "directive",
    "enum",
    "extend",
    "false",
    "fragment",
    "implements",
    "input",
    "interface",
    "mutation",
    "null",
    "on",
    "query",
    "repeatable",
    "scalar",
    "schema",
    "subscription",
    "true",
    "type",
    "union",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out = Vec::new();
    let mut in_block_string = false;
    for (idx, raw) in text.lines().enumerate() {
        let marks = scan_line(raw, &mut in_block_string);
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
                if chars[i] == '\\' && i + 3 < n && chars[i + 1] == '"' && chars[i + 2] == '"' && chars[i + 3] == '"' {
                    i += 4;
                    continue;
                }
                if i + 2 < n && chars[i] == '"' && chars[i + 1] == '"' && chars[i + 2] == '"' {
                    i += 3;
                    *in_block = false;
                    break;
                }
                i += 1;
            }
            marks.push((start, i, Ink::String));
            continue;
        }

        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            marks.push((i, n, Ink::Comment));
            break;
        }
        if i + 2 < n && ch == '"' && chars[i + 1] == '"' && chars[i + 2] == '"' {
            let start = i;
            i += 3;
            *in_block = true;
            while i < n {
                if chars[i] == '\\' && i + 3 < n && chars[i + 1] == '"' && chars[i + 2] == '"' && chars[i + 3] == '"' {
                    i += 4;
                    continue;
                }
                if i + 2 < n && chars[i] == '"' && chars[i + 1] == '"' && chars[i + 2] == '"' {
                    i += 3;
                    *in_block = false;
                    break;
                }
                i += 1;
            }
            marks.push((start, i, Ink::String));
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
        if ch == '$' || ch == '@' {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ink = if ch == '$' {
                Ink::Variable
            } else {
                Ink::Function
            };
            marks.push((start, i, ink));
            continue;
        }
        if ch.is_ascii_digit() || (ch == '-' && i + 1 < n && chars[i + 1].is_ascii_digit()) {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '+' | '-')) {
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
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                marks.push((start, i, Ink::Type));
            }
            continue;
        }
        if i + 2 < n && ch == '.' && chars[i + 1] == '.' && chars[i + 2] == '.' {
            marks.push((i, i + 3, Ink::Operator));
            i += 3;
            continue;
        }
        if matches!(ch, '=' | '!' | '|' | '&') {
            marks.push((i, i + 1, Ink::Operator));
            i += 1;
            continue;
        }
        if matches!(ch, '{' | '}' | '(' | ')' | '[' | ']' | ':' | ',') {
            marks.push((i, i + 1, Ink::Punctuation));
            i += 1;
            continue;
        }
        i += 1;
    }
    marks
}
