// The Markdown language's own staining: headings, quote and list marks, emphasis, links, code and its fences.

use std::path::{Path, PathBuf};

use crate::server::agent::tools::fs::lang::{self, Highlight, Ink, Stained, units};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight {
    scan,
    runs: Some(runs),
};

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<Stained> = Vec::new();
    let mut fence: Option<Open> = None;
    for (at, line) in raw.iter().enumerate() {
        let number = at + 1;
        if fence.is_some() {
            let open = fence.as_ref().expect("an open fence");
            if super::outline::closes(line, open.mark, open.run) {
                let open = fence.take().expect("an open fence");
                out.extend(open.stains(&raw[open.from..at]));
                let (begins, width) = units(line);
                let indent = line.len() - line.trim_start().len();
                out.push(Stained {
                    line: number,
                    from: begins[indent],
                    to: width,
                    ink: Ink::Punctuation,
                });
            }
            continue;
        }
        if let Some((mark, run)) = super::outline::fence(line) {
            let (begins, width) = units(line);
            let indent = line.len() - line.trim_start().len();
            out.push(Stained {
                line: number,
                from: begins[indent],
                to: width,
                ink: Ink::Punctuation,
            });
            fence = Some(Open {
                mark,
                run,
                line: number,
                from: at + 1,
                name: super::outline::info(line, mark),
            });
            continue;
        }
        out.extend(line_spans(number, line));
    }
    if let Some(open) = fence {
        out.extend(open.stains(&raw[open.from.min(raw.len())..]));
    }
    out
}

// The lines this text draws as code, fences and their bodies, at their own 1-based numbers.
fn runs(text: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<(char, usize)> = None;
    let mut from = 1usize;
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        if let Some((mark, run)) = open {
            if super::outline::closes(line, mark, run) {
                out.push((from, number));
                open = None;
            }
            continue;
        }
        if let Some((mark, run)) = super::outline::fence(line) {
            from = number;
            open = Some((mark, run));
        }
    }
    if open.is_some() {
        out.push((from, text.lines().count()));
    }
    out
}

// One open fence: its mark, its run, the line it opened on, the first body line, and the language its head named.
struct Open {
    mark: char,
    run: usize,
    line: usize,
    from: usize,
    name: Option<String>,
}

impl Open {
    // The body's stains, asked of the language the fence named, in the whole text's own line numbers; nothing when the fence named none, when no language answers to that name, when the named one knows no syntax, or when it is this language itself, since a document inside a document ends there.
    fn stains(&self, lines: &[&str]) -> Vec<Stained> {
        let Some(name) = self.name.as_deref() else {
            return Vec::new();
        };
        let Some(inner) = lang::named(name) else {
            return Vec::new();
        };
        if std::ptr::eq(inner, &super::LANGUAGE) {
            return Vec::new();
        }
        let Some(highlight) = inner.highlight else {
            return Vec::new();
        };
        let mut stains = (highlight.scan)(&lines.join("\n"), &fence_path(inner, name));
        for span in &mut stains {
            span.line += self.line;
        }
        stains
    }
}

// A path carrying the word a fence wrote as its suffix, so a language over several file kinds reads the kind from the name it was given; a word naming the language alone takes its first suffix.
fn fence_path(one: &lang::Language, name: &str) -> PathBuf {
    let suffix = one
        .suffixes
        .iter()
        .copied()
        .find(|suffix| suffix.eq_ignore_ascii_case(name))
        .or_else(|| one.suffixes.first().copied())
        .unwrap_or(name);
    PathBuf::from(format!("fence.{suffix}"))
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
