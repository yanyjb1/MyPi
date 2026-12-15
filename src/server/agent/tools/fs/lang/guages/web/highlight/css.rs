// The stylesheet reader: comments, quoted runs, its own words, at-rules, numbers and marks.

use crate::server::agent::tools::fs::lang::{Ink, Stained};

use super::Painter;

// The words a stylesheet reserves.
const KEYWORDS: &[&str] = &[
    "and",
    "as",
    "auto",
    "block",
    "both",
    "calc",
    "comment",
    "flex",
    "grid",
    "important",
    "inherit",
    "initial",
    "inline",
    "none",
    "not",
    "only",
    "or",
    "print",
    "screen",
    "solid",
    "unset",
    "var",
];

// The at-rules a stylesheet opens with.
const AT_RULES: &[&str] = &[
    "charset",
    "container",
    "document",
    "font-face",
    "import",
    "keyframes",
    "layer",
    "media",
    "namespace",
    "page",
    "property",
    "scope",
    "starting-style",
    "supports",
];

pub(super) fn scan(text: &str) -> Vec<Stained> {
    Painter::new(text).run(walk)
}

fn walk(p: &mut Painter) {
    let Some(ch) = p.peek(0) else {
        return;
    };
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
    if ch == '"' || ch == '\'' {
        p.quoted(ch);
        return;
    }
    if ch == '@' {
        let (line, from) = (p.line, p.col);
        p.eat(1);
        let mut word = String::new();
        while !p.done() && (p.cur().is_alphanumeric() || p.cur() == '-') {
            word.push(p.cur());
            p.eat(1);
        }
        let ink = if AT_RULES.contains(&word.as_str()) {
            Ink::Keyword
        } else {
            Ink::Function
        };
        p.span(line, from, ink);
        return;
    }
    if ch == '-'
        && p.peek(1) == Some('-')
        && p.peek(2)
            .is_some_and(|next| next.is_alphanumeric() || next == '_' || next == '-')
    {
        let (line, from) = (p.line, p.col);
        p.eat(2);
        while !p.done() {
            let at = p.cur();
            if at.is_alphanumeric() || at == '_' || at == '-' {
                p.eat(1);
            } else {
                break;
            }
        }
        p.span(line, from, Ink::Variable);
        return;
    }
    if ch.is_ascii_digit() {
        p.number();
        return;
    }
    if ch.is_alphanumeric() || ch == '_' {
        let (line, from) = (p.line, p.col);
        let mut word = String::new();
        while !p.done() {
            let at = p.cur();
            if at.is_alphanumeric() || at == '_' || at == '-' {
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
        } else if p.ahead() == Some(':') {
            Ink::Type
        } else {
            return;
        };
        p.span(line, from, ink);
        return;
    }
    if "{}[](),;:=.~*+>/!".contains(ch) {
        let (line, from) = (p.line, p.col);
        p.eat(1);
        p.span(line, from, Ink::Punctuation);
        return;
    }
    p.eat(1);
}
