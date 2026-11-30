// The JSON language's own staining: quoted names and values, numbers, the three literals, and its marks. A document has no comments.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The three bare words a document may hold.
const LITERALS: &[&str] = &["false", "null", "true"];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    for (line, text) in (1usize..).zip(text.lines()) {
        let (at, width) = crate::server::agent::tools::fs::lang::units(text);
        let chars: Vec<char> = text.chars().collect();
        let mut index = 0usize;
        let mut col = 0usize;
        while index < chars.len() {
            let ch = chars[index];
            if ch == '"' {
                let (from, to) = string(&chars, &at, &mut index, &mut col, width);
                out.push(Stained {
                    line,
                    from,
                    to,
                    ink: Ink::String,
                });
            } else if ch.is_ascii_digit() || ch == '-' {
                let from = col;
                while index < chars.len()
                    && (chars[index].is_ascii_digit() || "+-.eE".contains(chars[index]))
                {
                    col = at[index] + chars[index].len_utf16();
                    index += 1;
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Number,
                });
            } else if ch.is_ascii_alphabetic() {
                let from = col;
                let start = index;
                while index < chars.len() && chars[index].is_ascii_alphabetic() {
                    index += 1;
                }
                col = at[index];
                let word: String = chars[start..index].iter().collect();
                if LITERALS.contains(&word.as_str()) {
                    out.push(Stained {
                        line,
                        from,
                        to: col,
                        ink: Ink::Keyword,
                    });
                }
            } else if "{}[],:".contains(ch) {
                let from = col;
                col = at[index] + ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Punctuation,
                });
                index += 1;
            } else {
                col = at[index] + ch.len_utf16();
                index += 1;
            }
        }
    }
    out
}

// One quoted string, its escapes and its units, as one span.
fn string(
    chars: &[char],
    at: &[usize],
    index: &mut usize,
    col: &mut usize,
    width: usize,
) -> (usize, usize) {
    let from = *col;
    *col = at[*index] + 1;
    *index += 1;
    while *index < chars.len() {
        let ch = chars[*index];
        if ch == '\\' {
            let step = chars.get(*index + 1).map_or(1, |_| 2);
            *col = at[(*index + step).min(chars.len())];
            *index += step;
            continue;
        }
        *col = at[*index] + ch.len_utf16();
        *index += 1;
        if ch == '"' {
            break;
        }
    }
    (from, (*col).min(width))
}
