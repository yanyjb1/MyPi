// The CMake staining: comments, strings, variables, generator expressions, commands, and flags.

use std::path::Path;

use super::outline::{has_bracket_close, starts_bracket_comment};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, stain_line};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

const CONTROL_CMDS: &[&str] = &[
    "block",
    "break",
    "continue",
    "else",
    "elseif",
    "endblock",
    "endforeach",
    "endfunction",
    "endif",
    "endmacro",
    "endwhile",
    "foreach",
    "function",
    "if",
    "include",
    "macro",
    "return",
    "while",
];

const CONSTANTS: &[&str] = &[
    "AND",
    "CACHE",
    "COMPONENTS",
    "CONFIG",
    "DEFINED",
    "EXISTS",
    "FALSE",
    "FORCE",
    "INTERFACE",
    "LANGUAGES",
    "MATCHES",
    "MODULE",
    "NOT",
    "OBJECT",
    "OFF",
    "ON",
    "OR",
    "PARENT_SCOPE",
    "PRIVATE",
    "PROPERTIES",
    "PUBLIC",
    "QUIET",
    "REQUIRED",
    "SHARED",
    "STATIC",
    "STREQUAL",
    "TARGET",
    "TRUE",
    "VERSION",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out = Vec::new();
    let mut bracket_comment_eq: Option<usize> = None;

    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        if let Some(eq) = bracket_comment_eq {
            let n = raw.chars().count();
            if has_bracket_close(raw, eq) {
                bracket_comment_eq = None;
            }
            out.extend(stain_line(line, raw, vec![(0, n, Ink::Comment)]));
            continue;
        }
        let marks = scan_line(raw, &mut bracket_comment_eq);
        out.extend(stain_line(line, raw, marks));
    }
    out
}

fn scan_line(raw: &str, bracket_comment_eq: &mut Option<usize>) -> Vec<(usize, usize, Ink)> {
    let chars: Vec<char> = raw.chars().collect();
    let n = chars.len();
    let mut marks = Vec::new();
    let mut i = 0usize;

    while i < n {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            let tail: String = chars[i..].iter().collect();
            if let Some(eq) = starts_bracket_comment(&tail) {
                if !has_bracket_close(&tail[2 + eq + 1..], eq) {
                    *bracket_comment_eq = Some(eq);
                }
            }
            marks.push((i, n, Ink::Comment));
            break;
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
        if ch == '$' {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            if i < n && chars[i] == '{' {
                i += 1;
                while i < n && chars[i] != '}' {
                    i += 1;
                }
                if i < n {
                    i += 1;
                }
                marks.push((start, i, Ink::Variable));
                continue;
            }
            if i == start + 1 && i < n && chars[i] == '<' {
                let mut depth = 1usize;
                i += 1;
                while i < n && depth > 0 {
                    if chars[i] == '<' {
                        depth += 1;
                    } else if chars[i] == '>' {
                        depth -= 1;
                    }
                    i += 1;
                }
                marks.push((start, i, Ink::Variable));
                continue;
            }
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut look = i;
            while look < n && (chars[look] == ' ' || chars[look] == '\t') {
                look += 1;
            }
            if look < n && chars[look] == '(' {
                let lower = word.to_ascii_lowercase();
                let ink = if CONTROL_CMDS.contains(&lower.as_str()) {
                    Ink::Keyword
                } else {
                    Ink::Function
                };
                marks.push((start, i, ink));
            } else if CONSTANTS.contains(&word.as_str()) {
                marks.push((start, i, Ink::Keyword));
            }
            continue;
        }
        if matches!(ch, '(' | ')') {
            marks.push((i, i + 1, Ink::Punctuation));
            i += 1;
            continue;
        }
        i += 1;
    }
    marks
}
