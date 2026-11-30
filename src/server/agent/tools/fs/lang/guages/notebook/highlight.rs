// The notebook language's own staining: a notebook is one JSON document, so its keys, its strings and its numbers.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The bare words a document may hold.
const LITERALS: &[&str] = &["false", "null", "true"];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    for (line, raw) in (1usize..).zip(text.lines()) {
        let (at, _) = crate::server::agent::tools::fs::lang::units(raw);
        let chars: Vec<char> = raw.chars().collect();
        let mut index = 0usize;
        let mut col = 0usize;
        while index < chars.len() {
            let ch = chars[index];
            if ch == '"' {
                let from = col;
                let mut step = index + 1;
                while step < chars.len() {
                    if chars[step] == '\\' {
                        step += 2;
                        continue;
                    }
                    if chars[step] == '"' {
                        step += 1;
                        break;
                    }
                    step += 1;
                }
                let step = step.min(chars.len());
                col = at[step];
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::String,
                });
                index = step;
                continue;
            }
            if ch.is_ascii_digit() || ch == '-' {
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
                continue;
            }
            if ch.is_ascii_alphabetic() {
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
                continue;
            }
            if "{}[],:".contains(ch) {
                let from = col;
                col = at[index] + ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Punctuation,
                });
                index += 1;
                continue;
            }
            col = at[index] + ch.len_utf16();
            index += 1;
        }
    }
    out
}
