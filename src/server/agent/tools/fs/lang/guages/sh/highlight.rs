// The shell language's own staining: comments, quotes, heredoc bodies, variables, keywords, calls and marks.

use std::path::Path;

use super::outline::{self, Lit};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, units};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan };

// The words the shell reserves. A builtin is a command like any other, and paints as one.
const KEYWORDS: &[&str] = &[
    "case", "coproc", "do", "done", "elif", "else", "esac", "fi", "for", "function", "if", "in",
    "select", "then", "time", "until", "while",
];

// The words that put the next word back where a command would stand.
const HEADS: &[&str] = &["do", "elif", "else", "function", "in", "then", "time", "!"];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let read = outline::read(text);
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<Stained> = Vec::new();
    for (at, code) in read.code.iter().enumerate() {
        let Some(text) = raw.get(at) else {
            continue;
        };
        let covered = covered(at, text, &read.lits);
        let mut marks = words(code, &covered);
        marks.extend(
            read.lits
                .iter()
                .filter(|lit| lit.line == at)
                .map(|lit| (lit.from, lit.to, lit.ink)),
        );
        marks.sort_by_key(|(from, _, _)| *from);
        out.extend(frames(at + 1, text, marks));
    }
    out
}

// Which chars of one line stand inside a literal, and are read no further.
fn covered(line: usize, raw: &str, lits: &[Lit]) -> Vec<bool> {
    let mut out = vec![false; raw.chars().count()];
    for lit in lits.iter().filter(|lit| lit.line == line) {
        for at in lit.from..lit.to.min(out.len()) {
            out[at] = true;
        }
    }
    out
}

// One line's code, cut into the spans a reader sees.
fn words(code: &str, covered: &[bool]) -> Vec<(usize, usize, Ink)> {
    let chars: Vec<char> = code.chars().collect();
    let mut out: Vec<(usize, usize, Ink)> = Vec::new();
    let mut at = 0usize;
    // Whether the word about to be read stands where a command would.
    let mut head = true;
    while at < chars.len() {
        let ch = chars[at];
        if covered.get(at).copied().unwrap_or(false) {
            while covered.get(at).copied().unwrap_or(false) {
                at += 1;
            }
            head = false;
            continue;
        }
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        if ch == '$' {
            let (from, to) = variable(&chars, at);
            out.push((from, to, Ink::Keyword));
            at = to;
            head = false;
            continue;
        }
        if ch.is_ascii_digit() {
            let from = at;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            out.push((from, at, Ink::Number));
            head = false;
            continue;
        }
        if name(ch) {
            let from = at;
            while at < chars.len() && name(chars[at]) {
                at += 1;
            }
            let word: String = chars[from..at].iter().collect();
            // A word where a command stands is the command; its arguments are plain, and so is an assignment's own name.
            let ink = if KEYWORDS.contains(&word.as_str()) {
                Some(Ink::Keyword)
            } else if head && chars.get(at) != Some(&'=') {
                Some(Ink::Function)
            } else {
                None
            };
            if let Some(ink) = ink {
                out.push((from, at, ink));
            }
            head = HEADS.contains(&word.as_str());
            continue;
        }
        if ";|&<>!".contains(ch) {
            out.push((at, at + 1, Ink::Operator));
            head = !matches!(ch, '<' | '>');
            at += 1;
            continue;
        }
        if "(){}[]=".contains(ch) {
            out.push((at, at + 1, Ink::Punctuation));
            head = !matches!(ch, '[' | ']' | '=');
            at += 1;
            continue;
        }
        at += 1;
        head = false;
    }
    out
}

// Whether a char belongs to a command's name: the letters, digits and marks a shell allows in one.
fn name(ch: char) -> bool {
    ch.is_alphanumeric() || "_-.:+@/".contains(ch)
}

// One line's marks, in its own UTF-16 columns.
fn frames(line: usize, raw: &str, marks: Vec<(usize, usize, Ink)>) -> Vec<Stained> {
    let (at, _) = units(raw);
    let last = at.len() - 1;
    marks
        .into_iter()
        .filter_map(|(from, to, ink)| {
            let (from, to) = (at[from.min(last)], at[to.min(last)]);
            (to > from).then_some(Stained {
                line,
                from,
                to,
                ink,
            })
        })
        .collect()
}

// One variable reference, its `$` included: `${…}` runs to its brace, `$(…)` to its paren, `$1` and `$?` are one char, and a bare name runs to its last name char.
fn variable(chars: &[char], start: usize) -> (usize, usize) {
    let mut at = start + 1;
    if let Some(&open @ ('{' | '(')) = chars.get(at) {
        let close = if open == '{' { '}' } else { ')' };
        let mut depth = 1i64;
        while at < chars.len() {
            if chars[at] == open {
                depth += 1;
            } else if chars[at] == close {
                depth -= 1;
                if depth == 0 {
                    return (start, at + 1);
                }
            }
            at += 1;
        }
        return (start, chars.len());
    }
    while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
        at += 1;
    }
    // A lone `$` before a space names nothing; `$?`, `$#` and their kin are one char wide.
    if at == start + 1 {
        at += 1;
    }
    (start, at.min(chars.len()))
}