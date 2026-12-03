// The R language's own staining: comments, quotes, keywords, calls, numbers, operators and marks.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words the language reserves, constants and literals alike.
const KEYWORDS: &[&str] = &[
    "FALSE",
    "Inf",
    "NA",
    "NA_character_",
    "NA_integer_",
    "NA_real_",
    "NaN",
    "NULL",
    "TRUE",
    "break",
    "else",
    "for",
    "function",
    "if",
    "in",
    "next",
    "repeat",
    "return",
    "while",
];

// The operators a reader meets between names, in one word.
const OPERATORS: &str = "%+*/=<>!&|^~:?@$-";

// The brackets and separators that cut code into pieces.
const PUNCTUATION: &str = "()[]{},;";

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a quoted name may cross no line but a scan still reads the whole file.
struct Painter<'a> {
    text: &'a str,
    at: usize,
    line: usize,
    col: usize,
    out: Vec<Stained>,
}

impl<'a> Painter<'a> {
    fn new(text: &'a str) -> Painter<'a> {
        Painter {
            text,
            at: 0,
            line: 1,
            col: 0,
            out: Vec::new(),
        }
    }

    fn run(mut self) -> Vec<Stained> {
        while let Some(ch) = self.peek(0) {
            if ch == '#' {
                let (line, from) = (self.line, self.col);
                while self.peek(0).is_some_and(|c| c != '\n') {
                    self.eat(1);
                }
                self.push(line, from, Ink::Comment);
            } else if ch == '"' || ch == '\'' || ch == '`' {
                self.quote(ch);
            } else if ch.is_ascii_digit()
                || (ch == '.' && self.peek(1).is_some_and(|c| c.is_ascii_digit()))
            {
                let (line, from) = (self.line, self.col);
                self.number();
                self.push(line, from, Ink::Number);
            } else if named(ch) {
                self.word();
            } else if OPERATORS.contains(ch) {
                let (line, from) = (self.line, self.col);
                while self.peek(0).is_some_and(|c| OPERATORS.contains(c)) {
                    self.eat(1);
                }
                self.push(line, from, Ink::Operator);
            } else if PUNCTUATION.contains(ch) {
                let (line, from) = (self.line, self.col);
                self.eat(1);
                self.push(line, from, Ink::Punctuation);
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    fn quote(&mut self, close: char) {
        let (line, from) = (self.line, self.col);
        self.eat(1);
        while let Some(ch) = self.peek(0) {
            if ch == '\\' {
                self.eat(2);
                continue;
            }
            if ch == close || ch == '\n' && close != '`' {
                self.eat(1);
                break;
            }
            self.eat(1);
        }
        if self.line == line {
            self.push(line, from, Ink::String);
        }
    }

    fn number(&mut self) {
        while self.peek(0).is_some_and(named) {
            self.eat(1);
        }
    }

    fn word(&mut self) {
        let (line, from) = (self.line, self.col);
        let start = self.at;
        while self.peek(0).is_some_and(named) {
            self.eat(1);
        }
        let word = &self.text[start..self.at];
        let ink = if KEYWORDS.contains(&word) {
            Ink::Keyword
        } else if self.ahead() == Some('(') {
            Ink::Function
        } else {
            return;
        };
        self.push(line, from, ink);
    }

    fn push(&mut self, line: usize, from: usize, ink: Ink) {
        if self.line == line && self.col > from {
            self.out.push(Stained {
                line,
                from,
                to: self.col,
                ink,
            });
        }
    }

    // The next char that is not a space or a tab.
    fn ahead(&self) -> Option<char> {
        self.text[self.at..]
            .chars()
            .find(|ch| *ch != ' ' && *ch != '\t')
    }

    // The character `k` ahead.
    fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    fn eat(&mut self, n: usize) {
        for _ in 0..n {
            let Some(ch) = self.text[self.at..].chars().next() else {
                return;
            };
            if ch == '\n' {
                self.at += 1;
                self.line += 1;
                self.col = 0;
            } else {
                self.at += ch.len_utf8();
                self.col += ch.len_utf16();
            }
        }
    }
}

// Whether a char belongs to a name: a letter, a digit, a dot or an underscore.
fn named(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '.'
}
