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
pub(super) struct Painter {
    pub(super) chars: Vec<char>,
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

impl Painter {
    pub(super) fn new(text: &str) -> Painter {
        Painter {
            chars: text.chars().collect(),
            at: 0,
            line: 1,
            col: 0,
            open: None,
            out: Vec::new(),
        }
    }

    pub(super) fn run(mut self, walk: fn(&mut Painter)) -> Vec<Stained> {
        while self.at < self.chars.len() {
            walk(&mut self);
        }
        self.out
    }

    // Whether `want` stands here, whole.
    pub(super) fn starts(&self, want: &str) -> bool {
        want.chars()
            .enumerate()
            .all(|(k, ch)| self.peek(k) == Some(ch))
    }

    pub(super) fn peek(&self, k: usize) -> Option<char> {
        self.chars.get(self.at + k).copied()
    }

    // The next char that is not a space, a tab or a line ending.
    pub(super) fn ahead(&self) -> Option<char> {
        let mut at = self.at;
        while let Some(ch) = self.chars.get(at) {
            if !ch.is_whitespace() {
                return Some(*ch);
            }
            at += 1;
        }
        None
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
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch.is_alphanumeric() || ch == '_' || ch == '-' {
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
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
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
        while self.at < self.chars.len()
            && (self.chars[self.at].is_ascii_alphanumeric() || ".+-%".contains(self.chars[self.at]))
        {
            self.eat(1);
        }
        self.span(line, from, Ink::Number);
    }

    pub(super) fn eat(&mut self, n: usize) {
        for _ in 0..n {
            let Some(ch) = self.chars.get(self.at).copied() else {
                return;
            };
            if ch == '\n' {
                self.break_line();
            } else {
                self.at += 1;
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
