// The PowerShell language's own staining: comments, strings, variables, keywords, cmdlets, types and marks.

use std::path::Path;

use super::outline::{self, Lit};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, units};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words PowerShell reserves: the block and statement keywords a reader meets as code.
const KEYWORDS: &[&str] = &[
    "begin",
    "break",
    "catch",
    "class",
    "continue",
    "data",
    "define",
    "do",
    "dynamicparam",
    "else",
    "elseif",
    "end",
    "enum",
    "exit",
    "filter",
    "finally",
    "for",
    "foreach",
    "from",
    "function",
    "hidden",
    "if",
    "in",
    "param",
    "process",
    "return",
    "static",
    "switch",
    "throw",
    "trap",
    "try",
    "until",
    "using",
    "while",
    "workflow",
];

// The words that put the next word back where a command would stand.
const HEADS: &[&str] = &[
    "and", "band", "bnot", "bor", "bxor", "catch", "class", "do", "else", "elseif", "enum",
    "filter", "finally", "for", "foreach", "function", "if", "in", "not", "or", "return", "switch",
    "throw", "try", "until", "while", "workflow",
];

#[derive(Clone, Copy)]
struct Mood {
    head: bool,
}

impl Mood {
    fn word(&mut self, word: &str) {
        self.head = HEADS.iter().any(|kw| kw.eq_ignore_ascii_case(word));
    }
}

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let read = outline::read(text);
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<Stained> = Vec::new();
    let mut mood = Mood { head: true };
    for at in 0..read.code.len() {
        let Some(text) = raw.get(at) else {
            continue;
        };
        mood.head = true;
        let lits = read.lit_slice(at);
        let mut marks = words(read.code.at(at), lits, &mut mood);
        marks.extend(lits.iter().map(|lit| (lit.from, lit.to, lit.ink)));
        marks.sort_by_key(|(from, _, _)| *from);
        out.extend(frames(at + 1, text, marks));
    }
    for sub in &read.subs {
        let base = {
            let line = raw.get(sub.line).copied().unwrap_or("");
            let (at, _) = units(line);
            at.get(sub.col).copied().unwrap_or(0)
        };
        for stain in scan(&sub.body, _path) {
            let line = sub.line + stain.line;
            let (from, to) = if stain.line == 1 {
                (base + stain.from, base + stain.to)
            } else {
                (stain.from, stain.to)
            };
            out.push(Stained {
                line,
                from,
                to,
                ink: stain.ink,
            });
        }
    }
    out
}

fn lit_to(lits: &[Lit], i: usize) -> Option<usize> {
    lits.iter()
        .find(|lit| lit.from <= i && i < lit.to)
        .map(|lit| lit.to)
}

// One line's code cut into stained spans via a zero-copy `&str` cursor.
fn words(code: &str, lits: &[Lit], mood: &mut Mood) -> Vec<(usize, usize, Ink)> {
    let mut out: Vec<(usize, usize, Ink)> = Vec::new();
    let mut b = 0usize;
    let mut i = 0usize;

    while let Some(ch) = code[b..].chars().next() {
        if let Some(to) = lit_to(lits, i) {
            advance_to(code, &mut b, &mut i, to);
            mood.head = false;
            continue;
        }
        if ch.is_whitespace() {
            b += ch.len_utf8();
            i += 1;
            continue;
        }
        if ch == '$' {
            let from = i;
            let (next_b, next_i) = scan_variable(code, b, i);
            out.push((from, next_i, Ink::Variable));
            b = next_b;
            i = next_i;
            mood.head = false;
            continue;
        }
        if ch.is_ascii_digit() {
            let from = i;
            while let Some(c) = code[b..].chars().next() {
                if c.is_ascii_digit() || c == '.' {
                    b += c.len_utf8();
                    i += 1;
                } else {
                    break;
                }
            }
            out.push((from, i, Ink::Number));
            mood.head = false;
            continue;
        }
        if is_word_char(ch) {
            let from = i;
            let word_at = b;
            let mut prev_word = true;
            b += ch.len_utf8();
            i += 1;
            while let Some(c) = code[b..].chars().next() {
                if is_word_char(c) {
                    b += c.len_utf8();
                    i += 1;
                    prev_word = true;
                } else if c == '-' && prev_word && code[b + 1..].chars().next().is_some_and(is_word_char) {
                    b += 1;
                    i += 1;
                    prev_word = false;
                } else {
                    break;
                }
            }
            let word = &code[word_at..b];
            if KEYWORDS.iter().any(|kw| kw.eq_ignore_ascii_case(word)) {
                out.push((from, i, Ink::Keyword));
            } else if mood.head {
                out.push((from, i, Ink::Function));
            }
            mood.word(word);
            continue;
        }
        // A cast or type name at a command's place reads as one type literal, its brackets included.
        if ch == '['
            && mood.head
            && let Some(gap) = code[b..].chars().position(|c| c == ']')
        {
            let target = i + gap + 1;
            out.push((i, target, Ink::Type));
            advance_to(code, &mut b, &mut i, target);
            mood.head = false;
            continue;
        }
        if "(){}[],=".contains(ch) {
            out.push((i, i + 1, Ink::Punctuation));
            b += ch.len_utf8();
            i += 1;
            mood.head = matches!(ch, '(' | '{' | '[' | ',' | '=');
            continue;
        }
        if ";|&!<>+-*/%?:".contains(ch) {
            out.push((i, i + 1, Ink::Operator));
            b += ch.len_utf8();
            i += 1;
            mood.head = matches!(ch, '|' | ';' | '&');
            continue;
        }
        b += ch.len_utf8();
        i += 1;
        mood.head = false;
    }
    out
}

fn advance_to(code: &str, b: &mut usize, i: &mut usize, to: usize) {
    while *i < to {
        match code[*b..].chars().next() {
            Some(c) => {
                *b += c.len_utf8();
                *i += 1;
            }
            None => break,
        }
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

// One variable reference starting at `$`: `$name`, `$scope:name`, or automatic `$?`/`$$`/`$^`.
fn scan_variable(code: &str, start_b: usize, start_i: usize) -> (usize, usize) {
    let mut b = start_b + 1;
    let mut i = start_i + 1;
    let Some(first) = code[b..].chars().next() else {
        return (b, i);
    };
    if is_word_char(first) {
        while let Some(c) = code[b..].chars().next() {
            if is_word_char(c) {
                b += c.len_utf8();
                i += 1;
            } else {
                break;
            }
        }
        if code[b..].starts_with(':') && code[b + 1..].chars().next().is_some_and(is_word_char) {
            b += 1;
            i += 1;
            while let Some(c) = code[b..].chars().next() {
                if is_word_char(c) {
                    b += c.len_utf8();
                    i += 1;
                } else {
                    break;
                }
            }
        }
    } else {
        b += first.len_utf8();
        i += 1;
    }
    (b, i)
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
