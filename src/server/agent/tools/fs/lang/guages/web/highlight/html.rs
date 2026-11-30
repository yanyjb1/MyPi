// The page reader: comments, tags and their names, attribute names and values, entities, and the styles and scripts a page carries, each read by its own reader.

use crate::server::agent::tools::fs::lang::{Ink, Stained};

use super::{Painter, css, js};

pub(super) fn scan(text: &str) -> Vec<Stained> {
    Painter::new(text).run(walk)
}

// One tag the walk met: the name it carries, and whether it closes one.
struct Tag {
    name: String,
    close: bool,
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
    if ch == '<' {
        if let Some(tag) = tag(p)
            && !tag.close
        {
            body(p, &tag.name);
        }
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

// A stylesheet's or a script's body, read by that language's own reader and landed in the page's own lines and columns.
fn body(p: &mut Painter, name: &str) {
    let read: fn(&str) -> Vec<Stained> = match name {
        "style" => css::scan,
        "script" => js::scan,
        _ => return,
    };
    let stop = closing(&p.chars, p.at, name);
    let text: String = p.chars[p.at..stop].iter().collect();
    let (line, col) = (p.line, p.col);
    for span in read(&text) {
        let first = span.line == 1;
        p.out.push(Stained {
            line: if first { line } else { line + span.line - 1 },
            from: if first { span.from + col } else { span.from },
            to: if first { span.to + col } else { span.to },
            ink: span.ink,
        });
    }
    while p.at < stop {
        p.eat(1);
    }
}

// The place a body's own closing tag opens, or the page's end when it never closes.
fn closing(chars: &[char], from: usize, name: &str) -> usize {
    let want: Vec<char> = format!("</{name}").chars().collect();
    let mut at = from;
    while at + want.len() <= chars.len() {
        let here = chars[at..at + want.len()]
            .iter()
            .zip(&want)
            .all(|(have, want)| have.eq_ignore_ascii_case(want));
        if here {
            return at;
        }
        at += 1;
    }
    chars.len()
}

// One tag: its own marks, the name it carries, and each attribute's name and value.
fn tag(p: &mut Painter) -> Option<Tag> {
    let (line, from) = (p.line, p.col);
    p.eat(1);
    p.span(line, from, Ink::Punctuation);
    let close = p.peek(0) == Some('/');
    if close {
        let (line, from) = (p.line, p.col);
        p.eat(1);
        p.span(line, from, Ink::Punctuation);
    }
    let start = p.at;
    p.word(Ink::Keyword);
    let name: String = p.chars[start..p.at]
        .iter()
        .collect::<String>()
        .to_ascii_lowercase();
    while let Some(ch) = p.peek(0) {
        if ch == '>' {
            let (line, from) = (p.line, p.col);
            p.eat(1);
            p.span(line, from, Ink::Punctuation);
            return Some(Tag { name, close });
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
    None
}
