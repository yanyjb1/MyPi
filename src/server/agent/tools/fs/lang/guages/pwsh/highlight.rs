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

// What the next word of a line stands in: where a command would, or an argument's place.
#[derive(Clone, Copy)]
struct Mood {
    // Whether the next word stands where a command would.
    head: bool,
}

impl Mood {
    // What one word leaves behind it: a head word keeps the next word at a command's place.
    fn word(&mut self, lower: &str) {
        self.head = HEADS.contains(&lower);
    }
}

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let read = outline::read(text);
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<Stained> = Vec::new();
    let mut mood = Mood { head: true };
    for (at, code) in read.code.iter().enumerate() {
        let Some(text) = raw.get(at) else {
            continue;
        };
        // A newline ends the statement, so a new line's first word stands where a command would.
        mood.head = true;
        let covered = covered(at, text, &read.lits);
        let mut marks = words(code, &covered, &mut mood);
        marks.extend(
            read.lits
                .iter()
                .filter(|lit| lit.line == at)
                .map(|lit| (lit.from, lit.to, lit.ink)),
        );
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

// One line's code, cut into the spans a reader sees; `mood` carries what its first word stands in from the line before.
fn words(code: &str, covered: &[bool], mood: &mut Mood) -> Vec<(usize, usize, Ink)> {
    let chars: Vec<char> = code.chars().collect();
    let mut out: Vec<(usize, usize, Ink)> = Vec::new();
    let mut at = 0usize;

    while at < chars.len() {
        let ch = chars[at];

        if covered.get(at).copied().unwrap_or(false) {
            while covered.get(at).copied().unwrap_or(false) {
                at += 1;
            }
            mood.head = false;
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
            mood.head = false;
            continue;
        }
        if ch.is_ascii_digit() {
            let from = at;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            out.push((from, at, Ink::Number));
            mood.head = false;
            continue;
        }
        if is_name_start(ch) {
            let from = at;
            while at < chars.len() && is_name_char(&chars, at) {
                at += 1;
            }
            let word: String = chars[from..at].iter().collect();
            let lower = word.to_ascii_lowercase();
            if KEYWORDS.contains(&lower.as_str()) {
                out.push((from, at, Ink::Keyword));
            // A word where a command stands is the cmdlet; its arguments are plain.
            } else if mood.head {
                out.push((from, at, Ink::Function));
            }
            mood.word(&lower);
            continue;
        }
        // A cast or a type name at a command's place reads as one type literal, its brackets included.
        if ch == '['
            && mood.head
            && let Some(gap) = chars[at..].iter().position(|c| *c == ']')
        {
            out.push((at, at + gap + 1, Ink::Type));
            at += gap + 1;
            mood.head = false;
            continue;
        }
        if "(){}[],=".contains(ch) {
            out.push((at, at + 1, Ink::Punctuation));
            at += 1;
            mood.head = matches!(ch, '(' | '{' | '[' | ',' | '=');
            continue;
        }
        if ";|&!<>+-*/%?:".contains(ch) {
            out.push((at, at + 1, Ink::Operator));
            at += 1;
            mood.head = matches!(ch, '|' | ';' | '&');
            continue;
        }
        at += 1;
        mood.head = false;
    }
    out
}

// Whether a char may open a name: a letter, a digit or an underscore.
fn is_name_start(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

// Whether the char at `at` continues a name: a letter, a digit, an underscore, or a hyphen standing between two name chars so `Get-ChildItem` reads whole.
fn is_name_char(chars: &[char], at: usize) -> bool {
    let c = chars[at];
    if c.is_alphanumeric() || c == '_' {
        return true;
    }
    if c == '-' {
        let before = at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_');
        let after = chars
            .get(at + 1)
            .is_some_and(|next| next.is_alphanumeric() || *next == '_');
        return before && after;
    }
    false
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

// One variable reference, its `$` included: a name runs to its last name char, a `$scope:name` keeps the colon, and a lone `$` names nothing.
fn variable(chars: &[char], start: usize) -> (usize, usize) {
    let mut at = start + 1;
    match chars.get(at) {
        Some(c) if c.is_alphanumeric() || *c == '_' || "$?^".contains(*c) => {
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            if chars.get(at) == Some(&':')
                && chars
                    .get(at + 1)
                    .is_some_and(|next| next.is_alphanumeric() || *next == '_')
            {
                at += 1;
                while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                    at += 1;
                }
            }
        }
        Some(_) => at += 1,
        None => {}
    }
    (start, at.min(chars.len()))
}
