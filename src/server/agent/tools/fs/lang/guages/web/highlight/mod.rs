// The web group's own staining: the kind a file's suffix names picks the reader under this folder.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

mod css;
mod html;
mod js;

// Where the registry finds this group's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

fn scan(text: &str, path: &Path) -> Vec<Stained> {
    match super::outline::kind(path) {
        Some("css") => css::scan(text),
        Some("js") => js::scan(text),
        _ => html::scan(text),
    }
}

// One whole text, walked char by char so a token may cross a line. The three readers share this walk and nothing else.
pub(super) struct Painter<'a> {
    pub(super) text: &'a str,
    pub(super) at: usize,
    pub(super) line: usize,
    pub(super) col: usize,
    open: Option<Open>,
    pub(super) out: Vec<Stained>,
}

// The span being consumed: where it began on the line it began on.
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

    // Whether the whole text has been read.
    pub(super) fn done(&self) -> bool {
        self.at >= self.text.len()
    }

    // The char the cursor stands on.
    pub(super) fn cur(&self) -> char {
        self.text[self.at..].chars().next().unwrap_or('\0')
    }

    // Whether `want` stands here, whole.
    pub(super) fn starts(&self, want: &str) -> bool {
        self.text[self.at..].starts_with(want)
    }

    pub(super) fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    // The next char that is not a space, a tab or a line ending.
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

    // A word as these three languages name one, in the ink its reader gives it.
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

    // A quoted run from its opening char, escapes included.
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

    // A number as a stylesheet and a script write one.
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

    // A token still open ends its segment here and resumes at the next line's first column.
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
