// The TOML language's own staining: comments, its four strings, numbers and dates, its literals and its marks.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The bare words a document may hold.
const LITERALS: &[&str] = &["false", "inf", "nan", "true"];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a multi-line string may cross a line.
struct Painter<'a> {
    text: &'a str,
    at: usize,
    line: usize,
    col: usize,
    open: Option<Open>,
    out: Vec<Stained>,
}

// The span being consumed: where it began on the line it began on.
#[derive(Clone, Copy)]
struct Open {
    line: usize,
    from: usize,
    ink: Ink,
}

impl<'a> Painter<'a> {
    fn new(text: &'a str) -> Painter<'a> {
        Painter {
            text,
            at: 0,
            line: 1,
            col: 0,
            open: None,
            out: Vec::new(),
        }
    }

    fn run(mut self) -> Vec<Stained> {
        while self.at < self.text.len() {
            let ch = self.cur();
            if ch == '#' {
                self.begin(Ink::Comment);
                while self.at < self.text.len() && self.cur() != '\n' {
                    self.eat(1);
                }
                self.end();
            } else if ch == '"' || ch == '\'' {
                self.string(ch);
            } else if ch.is_ascii_digit() {
                self.begin(Ink::Number);
                while self.at < self.text.len()
                    && (self.cur().is_ascii_alphanumeric() || "+-.:_".contains(self.cur()))
                {
                    self.eat(1);
                }
                self.end();
            } else if ch.is_ascii_alphabetic() || ch == '_' {
                self.word();
            } else if "[]{}.,=".contains(ch) {
                self.begin(Ink::Punctuation);
                self.eat(1);
                self.end();
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    // A basic or literal string, one line or three.
    fn string(&mut self, quote: char) {
        self.begin(Ink::String);
        let many = self.peek(1) == Some(quote) && self.peek(2) == Some(quote);
        self.eat(if many { 3 } else { 1 });
        let mut marks = 0usize;
        while self.at < self.text.len() {
            let ch = self.cur();
            if ch == '\\' && quote == '"' {
                self.eat(2);
                continue;
            }
            if ch == quote {
                if many {
                    if self.peek(1) == Some(quote) && self.peek(2) == Some(quote) {
                        self.eat(3);
                        break;
                    }
                    marks += 1;
                    if marks > 2 {
                        break;
                    }
                    self.eat(1);
                    continue;
                }
                self.eat(1);
                break;
            }
            if ch == '\n' && !many {
                break;
            }
            self.eat(1);
        }
        self.end();
    }

    fn word(&mut self) {
        let (line, from) = (self.line, self.col);
        let start = self.at;
        while self.at < self.text.len() && (self.cur().is_ascii_alphanumeric() || self.cur() == '_')
        {
            self.eat(1);
        }
        let word = &self.text[start..self.at];
        if LITERALS.contains(&word) {
            self.span(line, from, Ink::Keyword);
        }
    }

    fn cur(&self) -> char {
        self.text[self.at..].chars().next().unwrap_or('\0')
    }

    fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    fn begin(&mut self, ink: Ink) {
        self.open = Some(Open {
            line: self.line,
            from: self.col,
            ink,
        });
    }

    fn span(&mut self, line: usize, from: usize, ink: Ink) {
        if self.line == line && self.col > from {
            self.out.push(Stained {
                line,
                from,
                to: self.col,
                ink,
            });
        }
    }

    fn end(&mut self) {
        if let Some(open) = self.open.take() {
            self.span(open.line, open.from, open.ink);
        }
    }

    fn eat(&mut self, n: usize) {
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
