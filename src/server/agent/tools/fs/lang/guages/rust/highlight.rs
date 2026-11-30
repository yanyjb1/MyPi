// The Rust language's own staining: comments, strings, keywords, macros, calls, types and marks.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words the language reserves.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "yield",
];

// The names a reader already knows as a type.
const TYPES: &[&str] = &[
    "Box", "Option", "Result", "Self", "String", "Vec", "bool", "char", "f32", "f64", "i128",
    "i16", "i32", "i64", "i8", "isize", "str", "u128", "u16", "u32", "u64", "u8", "usize",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a comment or a string may cross a line.
struct Painter {
    chars: Vec<char>,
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

impl Painter {
    fn new(text: &str) -> Painter {
        Painter {
            chars: text.chars().collect(),
            at: 0,
            line: 1,
            col: 0,
            open: None,
            out: Vec::new(),
        }
    }

    fn run(mut self) -> Vec<Stained> {
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if let Some((len, hashes)) = self.raw() {
                self.begin(Ink::String);
                self.eat(len);
                self.until('"', hashes);
                self.end();
            } else if ch == '/' && self.take(1) == Some('/') {
                self.begin(Ink::Comment);
                while self.at < self.chars.len() && self.chars[self.at] != '\n' {
                    self.eat(1);
                }
                self.end();
            } else if ch == '/' && self.take(1) == Some('*') {
                self.begin(Ink::Comment);
                self.block();
                self.end();
            } else if ch == '"' || (ch == 'b' && self.take(1) == Some('"')) {
                let lead = usize::from(ch == 'b');
                self.begin(Ink::String);
                self.eat(lead + 1);
                self.until('"', 0);
                self.end();
            } else if ch == '\'' {
                self.character();
            } else if ch.is_ascii_digit() {
                self.begin(Ink::Number);
                self.number();
                self.end();
            } else if ch.is_alphanumeric() || ch == '_' {
                self.word();
            } else if "+-*/%=<>!&|^?~".contains(ch) {
                self.begin(Ink::Operator);
                while self.at < self.chars.len() && "+-*/%=<>!&|^?~".contains(self.chars[self.at]) {
                    self.eat(1);
                }
                self.end();
            } else if "()[]{},;:.#".contains(ch) {
                self.begin(Ink::Punctuation);
                self.eat(1);
                self.end();
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    // The opening of a raw or byte-raw string, when one starts here: its width and how many hashes it carries.
    fn raw(&self) -> Option<(usize, usize)> {
        let mut at = 0;
        if self.peek(0) == Some('b') || self.peek(0) == Some('c') {
            at += 1;
        }
        if self.peek(at) != Some('r') {
            return None;
        }
        at += 1;
        let mut hashes = 0;
        while self.peek(at) == Some('#') {
            hashes += 1;
            at += 1;
        }
        (self.peek(at) == Some('"')).then_some((at + 1, hashes))
    }

    // A literal char, or a lifetime's tick, which names nothing to paint.
    fn character(&mut self) {
        let quoted =
            self.take(1) == Some('\\') || (self.peek(1).is_some() && self.peek(2) == Some('\''));
        if !quoted {
            self.eat(1);
            while self.at < self.chars.len()
                && (self.chars[self.at].is_alphanumeric() || self.chars[self.at] == '_')
            {
                self.eat(1);
            }
            return;
        }
        self.begin(Ink::String);
        self.eat(1);
        self.until('\'', 0);
        self.end();
    }

    fn word(&mut self) {
        let (line, from) = (self.line, self.col);
        let mut text = String::new();
        while self.at < self.chars.len()
            && (self.chars[self.at].is_alphanumeric() || self.chars[self.at] == '_')
        {
            text.push(self.chars[self.at]);
            self.eat(1);
        }
        let ink = if KEYWORDS.contains(&text.as_str()) {
            Ink::Keyword
        } else if self.macro_call() || self.ahead() == Some('(') {
            Ink::Function
        } else if TYPES.contains(&text.as_str())
            || text.chars().next().is_some_and(char::is_uppercase)
        {
            Ink::Type
        } else {
            return;
        };
        if self.line == line && self.col > from {
            self.out.push(Stained {
                line,
                from,
                to: self.col,
                ink,
            });
        }
    }

    // A macro name: the identifier a `!` follows, unless that `!` begins a `!=`.
    fn macro_call(&self) -> bool {
        self.peek(0) == Some('!') && self.peek(1) != Some('=')
    }

    fn number(&mut self) {
        let mut last = '\0';
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch.is_alphanumeric() || ch == '_' {
                last = ch;
                self.eat(1);
            } else if ch == '.' {
                self.eat(1);
                last = ch;
            } else if (ch == '+' || ch == '-') && (last == 'e' || last == 'E') {
                self.eat(1);
            } else {
                break;
            }
        }
    }

    // A comment's `/*` body, its depth counted so a nested comment still ends where it should.
    fn block(&mut self) {
        self.eat(2);
        let mut depth = 1usize;
        while self.at < self.chars.len() && depth > 0 {
            if self.chars[self.at] == '/' && self.take(1) == Some('*') {
                depth += 1;
                self.eat(2);
            } else if self.chars[self.at] == '*' && self.take(1) == Some('/') {
                depth -= 1;
                self.eat(2);
            } else {
                self.eat(1);
            }
        }
    }

    // Past the closing quote, and the hashes a raw string closes on.
    fn until(&mut self, close: char, hashes: usize) {
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch == '\\' && hashes == 0 {
                self.eat(2);
                continue;
            }
            if ch == close && (0..hashes).all(|k| self.peek(1 + k) == Some('#')) {
                self.eat(1 + hashes);
                return;
            }
            self.eat(1);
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

    fn take(&self, k: usize) -> Option<char> {
        self.peek(k)
    }

    fn begin(&mut self, ink: Ink) {
        self.open = Some(Open {
            line: self.line,
            from: self.col,
            ink,
        });
    }

    fn end(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        if self.line == open.line && self.col > open.from {
            self.out.push(Stained {
                line: open.line,
                from: open.from,
                to: self.col,
                ink: open.ink,
            });
        }
    }

    fn eat(&mut self, n: usize) {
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
            if self.col > open.from {
                self.out.push(Stained {
                    line: open.line,
                    from: open.from,
                    to: self.col,
                    ink: open.ink,
                });
            }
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
