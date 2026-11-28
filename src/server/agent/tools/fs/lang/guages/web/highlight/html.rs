// The page reader: comments, tags and their names, attribute names and values, entities, and the styles and scripts a page carries.

use crate::server::agent::tools::fs::lang::{Ink, Stained};

use super::Painter;

pub(super) fn scan(text: &str) -> Vec<Stained> {
    Painter::new(text).run(walk)
}

fn walk(p: &mut Painter) {
    let Some(ch) = p.peek(0) else {
        return;
    };
    if p.starts("<!--") {
        p.begin(Ink::Comment);
        p.eat(4);
        while p.at < p.chars.len() && !p.starts("-->") {
            p.eat(1);
        }
        p.eat(3);
        p.end();
        return;
    }
    if p.starts("<![CDATA[") {
        p.begin(Ink::String);
        p.eat(9);
        while p.at < p.chars.len() && !p.starts("]]>") {
            p.eat(1);
        }
        p.eat(3);
        p.end();
        return;
    }
    if p.starts("<!") || p.starts("<?") {
        p.begin(Ink::Keyword);
        while p.at < p.chars.len() && p.chars[p.at] != '>' {
            p.eat(1);
        }
        p.eat(1);
        p.end();
        return;
    }
    if ch == '<' || (ch == '/' && p.peek(1).is_some_and(|next| next.is_alphabetic())) {
        tag(p);
        return;
    }
    if ch == '&' {
        let (line, from) = (p.line, p.col);
        p.eat(1);
        while p.at < p.chars.len() && (p.chars[p.at].is_alphanumeric() || p.chars[p.at] == '#') {
            p.eat(1);
        }
        if p.peek(0) == Some(';') {
            p.eat(1);
        }
        p.span(line, from, Ink::Number);
        return;
    }
    p.eat(1);
}

// One tag: its own marks, the name it carries, and each attribute's name and value.
fn tag(p: &mut Painter) {
    let (line, from) = (p.line, p.col);
    p.eat(1);
    p.span(line, from, Ink::Punctuation);
    if p.peek(0) == Some('/') {
        let (line, from) = (p.line, p.col);
        p.eat(1);
        p.span(line, from, Ink::Punctuation);
    }
    p.word(Ink::Keyword);
    while p.at < p.chars.len() {
        let Some(ch) = p.peek(0) else {
            return;
        };
        if ch == '>' {
            let (line, from) = (p.line, p.col);
            p.eat(1);
            p.span(line, from, Ink::Punctuation);
            return;
        }
        if ch == '/' && p.peek(1) == Some('>') {
            let (line, from) = (p.line, p.col);
            p.eat(2);
            p.span(line, from, Ink::Punctuation);
            continue;
        }
        if ch == '=' {
            let (line, from) = (p.line, p.col);
            p.eat(1);
            p.span(line, from, Ink::Operator);
            continue;
        }
        if ch == '"' || ch == '\'' {
            p.quoted(ch);
            continue;
        }
        if ch.is_alphanumeric() || "_-:".contains(ch) {
            p.word(Ink::Type);
            continue;
        }
        p.eat(1);
    }
}
