// Shared char-by-char painter and suffix dispatch for web highlighting (HTML, CSS, JS).

use std::path::Path;

use super::{css, html, js};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this group's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

fn scan(text: &str, path: &Path) -> Vec<Stained> {
    match super::super::outline::kind(path) {
        Some("css") => css::scan(text),
        Some("js") => js::scan(text),
        _ => html::scan(text),
    }
}

// One whole text, walked char by char so a token may cross a line.
pub(super) struct Painter<'a> {
    pub(super) text: &'a str,
    pub(super) at: usize,
    pub(super) line: usize,
    pub(super) col: usize,
    open: Option<Open>,
    pub(super) out: Vec<Stained>,
}

#[derive(Clone, Copy)]
struct Open {
    line: usize,
    from: usize,
    ink: Ink,
}

impl<'a> Painter<'a> {
    pub(super) fn new(text: &'a str) -> Painter<'a> {
        Painter {
            text,
            at: 0,
            line: 1,
            col: 0,
            open: None,
            out: Vec::new(),
        }
    }

    pub(super) fn run(mut self, walk: fn(&mut Painter)) -> Vec<Stained> {
        while !self.done() {
            walk(&mut self);
        }
        self.out
    }

    pub(super) fn done(&self) -> bool {
        self.at >= self.text.len()
    }

    pub(super) fn cur(&self) -> char {
        self.text[self.at..].chars().next().unwrap_or('\0')
    }

    pub(super) fn starts(&self, want: &str) -> bool {
        self.text[self.at..].starts_with(want)
    }

    pub(super) fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    pub(super) fn ahead(&self) -> Option<char> {
        self.text[self.at..].chars().find(|ch| !ch.is_whitespace())
    }

    pub(super) fn begin(&mut self, ink: Ink) {
        self.open = Some(Open {
            line: self.line,
            from: self.col,
            ink,
        });
    }

    pub(super) fn span(&mut self, line: usize, from: usize, ink: Ink) {
        if self.line == line && self.col > from {
            self.out.push(Stained {
                line,
                from,
                to: self.col,
                ink,
            });
        }
    }

    pub(super) fn end(&mut self) {
        if let Some(open) = self.open.take() {
            self.span(open.line, open.from, open.ink);
        }
    }

    pub(super) fn word(&mut self, ink: Ink) {
        let (line, from) = (self.line, self.col);
        while !self.done() {
            let ch = self.cur();
            if ch.is_alphanumeric() || "_-:".contains(ch) {
                self.eat(1);
            } else {
                break;
            }
        }
        self.span(line, from, ink);
    }

    pub(super) fn quoted(&mut self, quote: char) {
        self.begin(Ink::String);
        self.eat(1);
        while !self.done() {
            let ch = self.cur();
            if ch == '\\' {
                self.eat(2);
                continue;
            }
            if ch == quote || ch == '\n' {
                self.eat(1);
                break;
            }
            self.eat(1);
        }
        self.end();
    }

    pub(super) fn number(&mut self) {
        let (line, from) = (self.line, self.col);
        while !self.done() && (self.cur().is_ascii_alphanumeric() || ".+-%".contains(self.cur())) {
            self.eat(1);
        }
        self.span(line, from, Ink::Number);
    }

    pub(super) fn eat(&mut self, n: usize) {
        for _ in 0..n {
            let Some(ch) = self.text[self.at..].chars().next() else {
                return;
            };
            if ch == '\n' {
                self.break_line();
            } else {
                self.at += ch.len_utf8();
                self.col += ch.len_utf16();
            }
        }
    }

    fn break_line(&mut self) {
        if let Some(open) = self.open {
            self.span(open.line, open.from, open.ink);
            self.open = Some(Open {
                line: open.line + 1,
                from: 0,
                ink: open.ink,
            });
        }
        self.at += 1;
        self.line += 1;
        self.col = 0;
    }
}
