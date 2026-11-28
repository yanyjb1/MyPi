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
    "this",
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

pub(super) fn scan(text: &str) -> Vec<Stained> {
    Painter::new(text).run(walk)
}

fn walk(p: &mut Painter) {
    let Some(ch) = p.peek(0) else {
        return;
    };
    if ch == '/' && p.peek(1) == Some('/') {
        p.begin(Ink::Comment);
        while p.at < p.chars.len() && p.chars[p.at] != '\n' {
            p.eat(1);
        }
        p.end();
        return;
    }
    if ch == '/' && p.peek(1) == Some('*') {
        p.begin(Ink::Comment);
        p.eat(2);
        while p.at < p.chars.len() {
            if p.chars[p.at] == '*' && p.peek(1) == Some('/') {
                p.eat(2);
                break;
            }
            p.eat(1);
        }
        p.end();
        return;
    }
    if ch == '"' || ch == '\'' || ch == '`' {
        p.quoted(ch);
        return;
    }
    if ch.is_ascii_digit() {
        p.number();
        return;
    }
    if ch.is_alphabetic() || "_$".contains(ch) {
        let (line, from) = (p.line, p.col);
        let mut word = String::new();
        while p.at < p.chars.len() {
            let at = p.chars[p.at];
            if at.is_alphanumeric() || "_$".contains(at) {
                word.push(at);
                p.eat(1);
            } else {
                break;
            }
        }
        let ink = if KEYWORDS.contains(&word.as_str()) {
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
        while p.at < p.chars.len() && "+-*/%=<>!&|^~?".contains(p.chars[p.at]) {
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
