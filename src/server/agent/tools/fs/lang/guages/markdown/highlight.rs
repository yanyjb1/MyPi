// The Markdown language's own staining: headings, quote and list marks, emphasis, links, code and its fences.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan };

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut fence: Option<char> = None;
    for (back, raw) in text.lines().enumerate() {
        let line = back + 1;
        let trimmed = raw.trim_start();
        if let Some(mark) = fence {
            let width = raw.encode_utf16().count();
            if width > 0 {
                out.push(Stained {
                    line,
                    from: 0,
                    to: width,
                    ink: Ink::String,
                });
            }
            if trimmed.starts_with(&mark.to_string().repeat(3)) {
                fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let mark = trimmed.chars().next().unwrap_or('`');
            let (at, width) = crate::server::agent::tools::fs::lang::units(raw);
            let indent = raw.len() - trimmed.len();
            out.push(Stained {
                line,
                from: at[indent],
                to: width,
                ink: Ink::Punctuation,
            });
            fence = Some(mark);
            continue;
        }
        out.extend(line_spans(line, raw));
    }
    out
}

fn line_spans(line: usize, raw: &str) -> Vec<Stained> {
    let (at, width) = crate::server::agent::tools::fs::lang::units(raw);
    let chars: Vec<char> = raw.chars().collect();
    let mut out: Vec<Stained> = Vec::new();
    let indent = raw.len() - raw.trim_start().len();
    let mut index = indent.min(chars.len());

    // A heading is its own mark and its whole text.
    if index < chars.len() && chars[index] == '#' {
        let mut level = index;
        while level < chars.len() && chars[level] == '#' {
            level += 1;
        }
        if level < chars.len() && chars[level] == ' ' {
            out.push(Stained {
                line,
                from: at[index],
                to: width,
                ink: Ink::Keyword,
            });
            return out;
        }
    }
    if index < chars.len() && chars[index] == '>' {
        out.push(Stained {
            line,
            from: at[index],
            to: width,
            ink: Ink::Comment,
        });
        return out;
    }
    if index < chars.len() && "-*+".contains(chars[index]) {
        let bullet = index + 1;
        if bullet >= chars.len() || chars[bullet] == ' ' || chars[bullet] == '\t' {
            out.push(Stained {
                line,
                from: at[index],
                to: at[bullet.min(at.len() - 1)],
                ink: Ink::Punctuation,
            });
            index = bullet;
        }
    }
    if chars[index..]
        .iter()
        .take_while(|ch| ch.is_ascii_digit())
        .count()
        > 0
    {
        let mut step = index;
        while step < chars.len() && (chars[step].is_ascii_digit() || chars[step] == '.') {
            step += 1;
        }
        if step > index && chars.get(step) == Some(&' ') {
            out.push(Stained {
                line,
                from: at[index],
                to: at[step.min(at.len() - 1)],
                ink: Ink::Punctuation,
            });
            index = step;
        }
    }
    while index < chars.len() {
        let ch = chars[index];
        if ch == '`' {
            let close = chars[index + 1..].iter().position(|c| *c == '`');
            let Some(close) = close else {
                index += 1;
                continue;
            };
            let end = index + 1 + close + 1;
            out.push(Stained {
                line,
                from: at[index],
                to: at[end],
                ink: Ink::String,
            });
            index = end;
            continue;
        }
        if ch == '[' && chars[index + 1..].contains(&']') {
            let close = index
                + 1
                + chars[index + 1..]
                    .iter()
                    .position(|c| *c == ']')
                    .unwrap_or(0);
            let after = close + 1;
            if chars.get(after) == Some(&'(') {
                let mut tail = after + 1;
                while tail < chars.len() && chars[tail] != ')' {
                    tail += 1;
                }
                let end = (tail + 1).min(chars.len());
                out.push(Stained {
                    line,
                    from: at[index],
                    to: at[end],
                    ink: Ink::Function,
                });
                index = end;
                continue;
            }
        }
        if ch == '*' || ch == '_' || ch == '~' {
            let mut run = index;
            while run < chars.len() && chars[run] == ch {
                run += 1;
            }
            out.push(Stained {
                line,
                from: at[index],
                to: at[run],
                ink: Ink::Operator,
            });
            index = run;
            continue;
        }
        index += 1;
    }
    out
}
