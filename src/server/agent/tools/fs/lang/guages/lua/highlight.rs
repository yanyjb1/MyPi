// The Lua language's own staining: comments and long comments, quoted and long strings, keywords, numbers and names.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words the language reserves.
const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a long comment or long string may cross a line.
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
            if ch == '-' && self.peek(1) == Some('-') {
                if let Some(level) = self.long(2) {
                    self.long_body(Ink::Comment, 2, level);
                } else {
                    self.begin(Ink::Comment);
                    while self.at < self.text.len() && self.cur() != '\n' {
                        self.eat(1);
                    }
                    self.end();
                }
            } else if ch == '[' {
                if let Some(level) = self.long(0) {
                    self.long_body(Ink::String, 0, level);
                } else {
                    self.begin(Ink::Punctuation);
                    self.eat(1);
                    self.end();
                }
            } else if ch == '"' || ch == '\'' {
                self.quote(ch);
            } else if ch.is_ascii_digit() {
                self.begin(Ink::Number);
                self.number();
                self.end();
            } else if ch.is_alphabetic() || ch == '_' {
                self.word();
            } else if "()[]{},;.:".contains(ch) {
                self.begin(Ink::Punctuation);
                self.eat(1);
                self.end();
            } else if "+-*/%^#<>=~&|".contains(ch) {
                self.begin(Ink::Operator);
                self.eat(1);
                self.end();
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    // The `=` level of a long bracket whose `[` stands `lead` chars ahead, when one opens there.
    fn long(&self, lead: usize) -> Option<usize> {
        let mut k = lead;
        if self.peek(k) != Some('[') {
            return None;
        }
        k += 1;
        let mut level = 0;
        while self.peek(k) == Some('=') {
            level += 1;
            k += 1;
        }
        (self.peek(k) == Some('[')).then_some(level)
    }

    // A long comment or string: an ink over `lead` opening chars, the bracket's own `[=*[`, its body, and its closing `]=*]`.
    fn long_body(&mut self, ink: Ink, lead: usize, level: usize) {
        self.begin(ink);
        self.eat(lead + level + 2);
        while self.at < self.text.len() {
            if self.cur() == ']' && self.closes(level) {
                self.eat(level + 2);
                break;
            }
            self.eat(1);
        }
        self.end();
    }

    // Whether a long body closes here: `]`, `level` equals, and `]`.
    fn closes(&self, level: usize) -> bool {
        let mut k = 1;
        for _ in 0..level {
            if self.peek(k) != Some('=') {
                return false;
            }
            k += 1;
        }
        self.peek(k) == Some(']')
    }

    // A quoted string opened by `quote`: a backslash holds the next char, and an unclosed quote ends at the line.
    fn quote(&mut self, quote: char) {
        self.begin(Ink::String);
        self.eat(1);
        while self.at < self.text.len() {
            let ch = self.cur();
            if ch == '\\' {
                self.eat(2);
                continue;
            }
            if ch == quote {
                self.eat(1);
                break;
            }
            if ch == '\n' {
                break;
            }
            self.eat(1);
        }
        self.end();
    }

    // A number: its digits, hex letters, dots and exponent signs, all of one piece.
    fn number(&mut self) {
        while self.at < self.text.len() {
            let ch = self.cur();
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' {
                self.eat(1);
            } else {
                break;
            }
        }
    }

    // A bare name: a keyword, a name a call follows, or a type initial. Any other name is left plain.
    fn word(&mut self) {
        let (line, from) = (self.line, self.col);
        let start = self.at;
        while self.at < self.text.len() && (self.cur().is_alphanumeric() || self.cur() == '_') {
            self.eat(1);
        }
        let text = &self.text[start..self.at];
        let ink = if text == "self" {
            Ink::Variable
        } else if KEYWORDS.contains(&text) {
            Ink::Keyword
        } else if self.ahead() == Some('(') {
            Ink::Function
        } else if text.chars().next().is_some_and(char::is_uppercase) {
            Ink::Type
        } else {
            return;
        };
        self.span(line, from, ink);
    }

    // The next char that is not a space or a tab.
    fn ahead(&self) -> Option<char> {
        self.text[self.at..]
            .chars()
            .find(|&ch| ch != ' ' && ch != '\t')
    }

    fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    // The char the cursor stands on.
    fn cur(&self) -> char {
        self.text[self.at..].chars().next().unwrap_or('\0')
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
