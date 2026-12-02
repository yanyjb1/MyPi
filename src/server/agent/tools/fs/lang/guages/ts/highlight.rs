// The TypeScript language's own staining: comments, strings, templates, keywords, types, functions, numbers and marks.

use std::path::Path;

use super::outline::{self, Lit};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, units};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words TypeScript reserves: the ones a reader meets as code and never as a name.
const KEYWORDS: &[&str] = &[
    "abstract",
    "any",
    "as",
    "asserts",
    "async",
    "await",
    "bigint",
    "boolean",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "constructor",
    "continue",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "if",
    "implements",
    "import",
    "in",
    "infer",
    "instanceof",
    "interface",
    "is",
    "keyof",
    "let",
    "module",
    "namespace",
    "never",
    "new",
    "null",
    "number",
    "object",
    "of",
    "override",
    "private",
    "protected",
    "public",
    "readonly",
    "return",
    "satisfies",
    "set",
    "static",
    "string",
    "super",
    "switch",
    "symbol",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "unique",
    "unknown",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

// The words whose next word stands a type's place.
const TYPED: &[&str] = &[
    "as",
    "extends",
    "implements",
    "instanceof",
    "keyof",
    "new",
    "of",
    "satisfies",
    "typeof",
];

// What the next word of a line stands in.
#[derive(Clone, Copy)]
pub(crate) struct Mood {
    // Whether the next word stands where a type would.
    pub(super) type_at: bool,
}

impl Mood {
    // What one word leaves behind it: a typed head puts the next word at a type's place.
    fn word(&mut self, lower: &str) {
        self.type_at = TYPED.contains(&lower);
    }
}

// One text's stains: the scan's literals plus the code left between them.
fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let read = outline::read(text);
    let mut out: Vec<Stained> = Vec::new();
    let mut mood = Mood { type_at: false };
    for (at, code) in read.code.iter().enumerate() {
        let Some(line) = read.raw.get(at) else {
            continue;
        };
        // A newline ends the statement, so a new line's first word stands in neither mood.
        mood.type_at = false;
        let covered = covered(at, &read.lits);
        let mut marks = words(code, &covered, &mut mood);
        marks.extend(
            read.lits
                .iter()
                .filter(|lit| lit.line == at)
                .map(|lit| (lit.from, lit.to, lit.ink)),
        );
        marks.sort_by_key(|(from, _, _)| *from);
        out.extend(frames(at + 1, line, marks));
    }
    out
}

// Which chars of one line stand inside a literal, and are read no further.
fn covered(line: usize, lits: &[Lit]) -> Vec<bool> {
    let width = lits
        .iter()
        .filter(|lit| lit.line == line)
        .map(|lit| lit.to)
        .max()
        .unwrap_or(0);
    let mut out = vec![false; width];
    for lit in lits.iter().filter(|lit| lit.line == line) {
        for at in lit.from..lit.to.min(out.len()) {
            out[at] = true;
        }
    }
    out
}

// Whether a char may open a name.
fn is_name_start(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

// One line's code, cut into the spans a reader sees.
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
            mood.type_at = false;
            continue;
        }
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        if ch.is_ascii_digit() {
            let from = at;
            while at < chars.len()
                && (chars[at].is_ascii_alphanumeric() || "_.xXoObB".contains(chars[at]))
            {
                at += 1;
            }
            out.push((from, at, Ink::Number));
            mood.type_at = false;
            continue;
        }
        if is_name_start(ch) {
            let from = at;
            while at < chars.len() && is_name_start(chars[at]) {
                at += 1;
            }
            let word: String = chars[from..at].iter().collect();
            let lower = word.to_ascii_lowercase();
            let ink = if KEYWORDS.contains(&lower.as_str()) {
                Some(Ink::Keyword)
            } else if mood.type_at || word.chars().next().is_some_and(char::is_uppercase) {
                Some(Ink::Type)
            } else {
                // A name inside parentheses or after a dot is a call; a bare one is a variable and stays unmarked.
                let before = chars[..from].iter().rev().find(|c| !c.is_whitespace());
                let after = chars.get(at);
                (after == Some(&'(') || before == Some(&'.')).then_some(Ink::Function)
            };
            if let Some(ink) = ink {
                out.push((from, at, ink));
            }
            mood.word(&lower);
            continue;
        }
        if "(){}[],;".contains(ch) {
            out.push((at, at + 1, Ink::Punctuation));
            at += 1;
            mood.type_at = matches!(ch, '(' | ',' | '{' | '[' | ';');
            continue;
        }
        if "=+-*/%<>!&|^~?:.".contains(ch) {
            out.push((at, at + 1, Ink::Operator));
            at += 1;
            mood.type_at = matches!(ch, ':' | '|' | '&');
            continue;
        }
        at += 1;
        mood.type_at = false;
    }
    out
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
