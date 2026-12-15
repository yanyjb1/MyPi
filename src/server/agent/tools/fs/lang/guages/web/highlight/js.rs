// The script reader: comments, quotes and template literals, its own words, calls, numbers and marks.

use crate::server::agent::tools::fs::lang::{Ink, Stained};

use super::Painter;

// The words a script reserves.
const KEYWORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "null",
    "of",
    "return",
    "set",
    "static",
    "super",
    "switch",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

// The names the language already declares for itself.
const TYPES: &[&str] = &[
    "Array", "Boolean", "Date", "Error", "JSON", "Map", "Math", "Number", "Object", "Promise",
    "RegExp", "Set", "String", "Symbol", "WeakMap", "WeakSet",
];

// Words after which a `/` opens a regular expression rather than dividing.
const BEFORE: &[&str] = &[
    "await",
    "case",
    "delete",
    "do",
    "else",
    "in",
    "instanceof",
    "new",
    "of",
    "return",
    "throw",
    "typeof",
    "void",
    "yield",
];

pub(super) fn scan(text: &str) -> Vec<Stained> {
    Painter::new(text).run(walk)
}

fn walk(p: &mut Painter) {
    let Some(ch) = p.peek(0) else {
        return;
    };
    if ch == '/' && p.peek(1) == Some('/') {
        p.begin(Ink::Comment);
        while !p.done() && p.cur() != '\n' {
            p.eat(1);
        }
        p.end();
        return;
    }
    if ch == '/' && p.peek(1) == Some('*') {
        p.begin(Ink::Comment);
        p.eat(2);
        while !p.done() {
            if p.cur() == '*' && p.peek(1) == Some('/') {
                p.eat(2);
                break;
            }
            p.eat(1);
        }
        p.end();
        return;
    }
    if ch == '`' {
        template(p);
        return;
    }
    if ch == '"' || ch == '\'' {
        p.quoted(ch);
        return;
    }
    if ch == '/' && regex_here(p) {
        regex(p);
        return;
    }
    if ch.is_ascii_digit() {
        p.number();
        return;
    }
    if ch.is_alphabetic() || "_$".contains(ch) {
        let (line, from) = (p.line, p.col);
        let mut word = String::new();
        while !p.done() {
            let at = p.cur();
            if at.is_alphanumeric() || "_$".contains(at) {
                word.push(at);
                p.eat(1);
            } else {
                break;
            }
        }
        let ink = if word == "this" {
            Ink::Variable
        } else if KEYWORDS.contains(&word.as_str()) {
            Ink::Keyword
        } else if p.ahead() == Some('(') {
            Ink::Function
        } else if TYPES.contains(&word.as_str())
            || word.chars().next().is_some_and(char::is_uppercase)
        {
            Ink::Type
        } else {
            return;
        };
        p.span(line, from, ink);
        return;
    }
    if "+-*/%=<>!&|^~?".contains(ch) {
        let (line, from) = (p.line, p.col);
        while !p.done() && "+-*/%=<>!&|^~?".contains(p.cur()) {
            p.eat(1);
        }
        p.span(line, from, Ink::Operator);
        return;
    }
    if "()[]{},;:.".contains(ch) {
        let (line, from) = (p.line, p.col);
        p.eat(1);
        p.span(line, from, Ink::Punctuation);
        return;
    }
    p.eat(1);
}

// A template literal: its text is a string, but every `${ … }` hole is JavaScript again.
fn template(p: &mut Painter) {
    p.begin(Ink::String);
    p.eat(1);
    while !p.done() {
        match p.cur() {
            '\\' => p.eat(2),
            '`' => {
                p.eat(1);
                break;
            }
            '$' if p.peek(1) == Some('{') => hole(p),
            _ => p.eat(1),
        }
    }
    p.end();
}

// The code inside one `${ … }`, run as JavaScript until the brace that closes it.
fn hole(p: &mut Painter) {
    p.end();
    p.eat(2);
    let mut depth = 0usize;
    while !p.done() {
        match p.cur() {
            '{' => {
                depth += 1;
                p.eat(1);
            }
            '}' if depth == 0 => {
                p.eat(1);
                break;
            }
            '}' => {
                depth -= 1;
                p.eat(1);
            }
            _ => walk(p),
        }
    }
    p.begin(Ink::String);
}

// A regular-expression literal: its body and flags, up to the slash that closes it outside a class.
fn regex(p: &mut Painter) {
    p.begin(Ink::String);
    p.eat(1);
    let mut class = false;
    while !p.done() {
        match p.cur() {
            '\\' => p.eat(2),
            '[' => {
                class = true;
                p.eat(1);
            }
            ']' => {
                class = false;
                p.eat(1);
            }
            '/' if !class => {
                p.eat(1);
                break;
            }
            '\n' => break,
            _ => p.eat(1),
        }
    }
    while !p.done() && p.cur().is_ascii_alphabetic() {
        p.eat(1);
    }
    p.end();
}

// Whether a `/` here opens a regular expression rather than dividing: only where an operand may begin.
fn regex_here(p: &Painter) -> bool {
    let before = p.text[..p.at].trim_end();
    match before.chars().next_back() {
        None => true,
        Some(c) if c.is_alphanumeric() || c == '_' || c == '$' => {
            let word =
                before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '$');
            let tail = &before[word.len()..];
            BEFORE.contains(&tail)
        }
        Some(')' | ']') => false,
        Some(_) => true,
    }
}
