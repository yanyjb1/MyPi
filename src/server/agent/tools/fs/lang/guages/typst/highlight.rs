// The Typst language's own staining: headings, comments, strings, math, script directives and inline raw.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut fence: Option<usize> = None;
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        if let Some(run) = fence {
            if super::outline::closes(line, run) {
                whole(line, number, Ink::Punctuation, &mut out);
                fence = None;
            }
            continue;
        }
        if let Some(run) = super::outline::opens(line) {
            whole(line, number, Ink::Punctuation, &mut out);
            fence = Some(run);
            continue;
        }
        line_spans(line, number, &mut out);
    }
    out
}

// One whole line in one ink, when it carries anything.
fn whole(line: &str, number: usize, ink: Ink, out: &mut Vec<Stained>) {
    let to = width(line);
    if to > 0 {
        out.push(Stained {
            line: number,
            from: 0,
            to,
            ink,
        });
    }
}

// One line's spans: a heading is one keyword run, and elsewhere comments, strings, math, directives and inline raw are picked out.
fn line_spans(line: &str, number: usize, out: &mut Vec<Stained>) {
    if super::outline::heading(line).is_some() {
        whole(line, number, Ink::Keyword, out);
        return;
    }
    let units: Vec<char> = line.chars().collect();
    let mut off: Vec<usize> = Vec::with_capacity(units.len() + 1);
    let mut w = 0;
    for one in &units {
        off.push(w);
        w += one.len_utf16();
    }
    off.push(w);
    let mut i = 0;
    while i < units.len() {
        let ch = units[i];
        if ch == '/' && units.get(i + 1) == Some(&'/') {
            push(number, off[i], off[units.len()], Ink::Comment, out);
            return;
        }
        if ch == '/' && units.get(i + 1) == Some(&'*') {
            let mut j = i + 2;
            while j + 1 < units.len() {
                if units[j] == '*' && units[j + 1] == '/' {
                    j += 2;
                    break;
                }
                j += 1;
            }
            let j = j.min(units.len());
            push(number, off[i], off[j], Ink::Comment, out);
            i = j;
            continue;
        }
        if ch == '$' {
            let mut j = i + 1;
            while j < units.len() {
                if units[j] == '$' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let j = j.min(units.len());
            push(number, off[i], off[j], Ink::Function, out);
            i = j;
            continue;
        }
        if ch == '"' {
            let mut j = i + 1;
            while j < units.len() {
                if units[j] == '\\' {
                    j += 2;
                    continue;
                }
                if units[j] == '"' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let j = j.min(units.len());
            push(number, off[i], off[j], Ink::String, out);
            i = j;
            continue;
        }
        if ch == '#' {
            let mut j = i + 1;
            if j < units.len() && (units[j].is_alphabetic() || units[j] == '_') {
                while j < units.len()
                    && (units[j].is_alphanumeric() || units[j] == '_' || units[j] == '-')
                {
                    j += 1;
                }
                push(number, off[i], off[j], Ink::Keyword, out);
                i = j;
                continue;
            }
        }
        if ch == '`' {
            let mut j = i + 1;
            while j < units.len() && units[j] != '`' {
                j += 1;
            }
            if j < units.len() {
                j += 1;
            }
            let j = j.min(units.len());
            push(number, off[i], off[j], Ink::String, out);
            i = j;
            continue;
        }
        i += 1;
    }
}

// One span, dropped when it covers nothing.
fn push(line: usize, from: usize, to: usize, ink: Ink, out: &mut Vec<Stained>) {
    if to > from {
        out.push(Stained {
            line,
            from,
            to,
            ink,
        });
    }
}

// A line's width in a front end's units.
fn width(line: &str) -> usize {
    line.chars().map(char::len_utf16).sum()
}
