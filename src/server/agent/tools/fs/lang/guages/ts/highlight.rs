// The TypeScript language's own staining: comments, strings, templates, keywords, types, functions, numbers and marks.

use std::path::Path;

use super::outline::{self, Lit, Read};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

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

// One text's stains: the scan's literals plus the code left between them.
fn scan(text: &str, path: &Path) -> Vec<Stained> {
    let read = outline::read(text, outline::is_jsx(path));
    let mut out: Vec<Stained> = Vec::new();
    let mut mood = Mood { type_at: false };
    for at in 0..read.len() {
        // A newline ends the statement, so a new line's first word stands in neither mood.
        mood.type_at = false;
        let mut marks = words(&read, at, &mut mood);
        marks.extend(
            read.lit_slice(at)
                .iter()
                .map(|lit| (lit.from, lit.to, lit.ink)),
        );
        marks.sort_by_key(|(from, _, _)| *from);
        out.extend(frames(&read, at, marks));
    }
    out
}

// Whether a char may open a name.
fn is_name_start(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

// The literal segment covering a char index, and where it ends.
fn lit_to(lits: &[Lit], i: usize) -> Option<usize> {
    lits.iter()
        .find(|lit| lit.from <= i && i < lit.to)
        .map(|lit| lit.to)
}

// One line's code, cut into the spans a reader sees.
fn words(read: &Read, at: usize, mood: &mut Mood) -> Vec<(usize, usize, Ink)> {
    let code = read.at(at);
    let lits = read.lit_slice(at);
    let mut out: Vec<(usize, usize, Ink)> = Vec::new();
    let mut b = 0usize;
    let mut i = 0usize;
    let mut before: Option<char> = None;
    while let Some(ch) = code[b..].chars().next() {
        if let Some(to) = lit_to(lits, i) {
            while i < to {
                match code[b..].chars().next() {
                    Some(c) => {
                        b += c.len_utf8();
                        i += 1;
                    }
                    None => break,
                }
            }
            mood.type_at = false;
            continue;
        }
        if ch.is_whitespace() {
            b += ch.len_utf8();
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() {
            let from = i;
            while let Some(c2) = code[b..].chars().next() {
                if c2.is_ascii_alphanumeric() || "_.xXoObB".contains(c2) {
                    b += c2.len_utf8();
                    i += 1;
                } else {
                    break;
                }
            }
            out.push((from, i, Ink::Number));
            before = code[..b].chars().next_back();
            mood.type_at = false;
            continue;
        }
        if is_name_start(ch) {
            let from = i;
            let word_at = b;
            while let Some(c2) = code[b..].chars().next() {
                if is_name_start(c2) {
                    b += c2.len_utf8();
                    i += 1;
                } else {
                    break;
                }
            }
            let word = &code[word_at..b];
            let after = code[b..].chars().next();
            let ink = if word == "this" {
                Some(Ink::Variable)
            } else if KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(word)) {
                Some(Ink::Keyword)
            } else if mood.type_at || word.chars().next().is_some_and(char::is_uppercase) {
                Some(Ink::Type)
            } else {
                // A name inside parentheses or after a dot is a call; a bare one is a variable and stays unmarked.
                (after == Some('(') || before == Some('.')).then_some(Ink::Function)
            };
            if let Some(ink) = ink {
                out.push((from, i, ink));
            }
            mood.type_at = TYPED.iter().any(|k| k.eq_ignore_ascii_case(word));
            before = word.chars().next_back();
            continue;
        }
        if "(){}[],;".contains(ch) {
            out.push((i, i + 1, Ink::Punctuation));
            b += ch.len_utf8();
            i += 1;
            before = Some(ch);
            mood.type_at = matches!(ch, '(' | ',' | '{' | '[' | ';');
            continue;
        }
        if "=+-*/%<>!&|^~?:.".contains(ch) {
            out.push((i, i + 1, Ink::Operator));
            b += ch.len_utf8();
            i += 1;
            before = Some(ch);
            mood.type_at = matches!(ch, ':' | '|' | '&');
            continue;
        }
        b += ch.len_utf8();
        i += 1;
        before = Some(ch);
        mood.type_at = false;
    }
    out
}

// One line's marks, in its own UTF-16 columns: the char edges of each span walked once, left to right.
fn frames(read: &Read, at: usize, marks: Vec<(usize, usize, Ink)>) -> Vec<Stained> {
    let raw = read.raw_at(at);
    let line = at + 1;
    let mut out: Vec<Stained> = Vec::new();
    let mut chars = raw.chars();
    let mut idx = 0usize;
    let mut col = 0usize;
    let mut cur = chars.next();
    for (from, to, ink) in marks {
        while idx < from {
            let Some(c) = cur else {
                break;
            };
            col += c.len_utf16();
            idx += 1;
            cur = chars.next();
        }
        let begin = col;
        while idx < to {
            let Some(c) = cur else {
                break;
            };
            col += c.len_utf16();
            idx += 1;
            cur = chars.next();
        }
        let end = col;
        if end > begin {
            out.push(Stained {
                line,
                from: begin,
                to: end,
                ink,
            });
        }
    }
    out
}
