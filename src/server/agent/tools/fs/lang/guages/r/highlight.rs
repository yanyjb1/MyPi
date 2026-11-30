// The R language's own staining: comments, quotes, keywords, calls, known types and marks.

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

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a quoted name may cross no line but a scan still reads the whole file.
struct Painter {
    chars: Vec<char>,
    at: usize,
    line: usize,
    col: usize,
    out: Vec<Stained>,
}

impl Painter {
    fn new(text: &str) -> Painter {
        Painter {
            chars: text.chars().collect(),
            at: 0,
            line: 1,
            col: 0,
            out: Vec::new(),
        }
    }

    fn run(mut self) -> Vec<Stained> {
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch == '#' {
                let (line, from) = (self.line, self.col);
                while self.at < self.chars.len() && self.chars[self.at] != '\n' {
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
            } else if ch.is_alphanumeric() || ch == '_' || ch == '.' {
                self.word();
            } else if "%+*/=<>!&|^~:?@$-".contains(ch) {
                let (line, from) = (self.line, self.col);
                while self.at < self.chars.len()
                    && "%+*/=<>!&|^~:?@$-".contains(self.chars[self.at])
                {
                    self.eat(1);
                }
                self.push(line, from, Ink::Operator);
            } else if "()[]{},;".contains(ch) {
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
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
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
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch.is_alphanumeric() || ch == '_' || ch == '.' {
                self.eat(1);
            } else {
                break;
            }
        }
    }

    fn word(&mut self) {
        let (line, from) = (self.line, self.col);
        let mut text = String::new();
        while self.at < self.chars.len()
            && (self.chars[self.at].is_alphanumeric() || "._".contains(self.chars[self.at]))
        {
            text.push(self.chars[self.at]);
            self.eat(1);
        }
        let ink = if KEYWORDS.contains(&text.as_str()) {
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
        let mut at = self.at;
        while let Some(ch) = self.chars.get(at) {
            if *ch != ' ' && *ch != '\t' {
                return Some(*ch);
            }
            at += 1;
        }
        None
    }

    fn peek(&self, k: usize) -> Option<char> {
        self.chars.get(self.at + k).copied()
    }

    fn eat(&mut self, n: usize) {
        for _ in 0..n {
            let Some(ch) = self.chars.get(self.at).copied() else {
                return;
            };
            if ch == '\n' {
                self.at += 1;
                self.line += 1;
                self.col = 0;
            } else {
                self.at += 1;
                self.col += ch.len_utf16();
            }
        }
    }
}
