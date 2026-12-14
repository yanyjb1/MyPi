// The SQL language's own staining: keywords, comments, the several string and name quotes, numbers and parameters.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The bare words SQL reserves, compared case-insensitively.
const KEYS: &[&str] = &[
    "add",
    "all",
    "alter",
    "and",
    "any",
    "as",
    "asc",
    "begin",
    "between",
    "by",
    "case",
    "cast",
    "check",
    "column",
    "commit",
    "constraint",
    "create",
    "cross",
    "default",
    "delete",
    "desc",
    "distinct",
    "domain",
    "drop",
    "else",
    "end",
    "except",
    "exists",
    "foreign",
    "from",
    "full",
    "function",
    "grant",
    "group",
    "having",
    "if",
    "in",
    "index",
    "inner",
    "insert",
    "intersect",
    "into",
    "is",
    "join",
    "key",
    "left",
    "like",
    "limit",
    "materialized",
    "natural",
    "not",
    "null",
    "offset",
    "on",
    "or",
    "order",
    "outer",
    "primary",
    "procedure",
    "references",
    "replace",
    "returning",
    "revoke",
    "right",
    "rollback",
    "schema",
    "select",
    "set",
    "table",
    "temporary",
    "then",
    "transaction",
    "trigger",
    "type",
    "union",
    "unique",
    "update",
    "values",
    "view",
    "when",
    "where",
    "with",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a comment, a string or a dollar body may cross a line.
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
                self.begin(Ink::Comment);
                while self.at < self.text.len() && self.cur() != '\n' {
                    self.eat(1);
                }
                self.end();
            } else if ch == '/' && self.peek(1) == Some('*') {
                self.block();
            } else if ch == '\'' {
                self.delimited(b'\'');
            } else if ch == '"' {
                self.delimited(b'"');
            } else if ch == '$' {
                self.dollar();
            } else if ch == ':' && self.peek(1).is_some_and(is_word_start) {
                self.begin(Ink::Operator);
                self.eat(1);
                while self.at < self.text.len() && is_word(self.cur()) {
                    self.eat(1);
                }
                self.end();
            } else if ch == '?' {
                self.begin(Ink::Operator);
                self.eat(1);
                self.end();
            } else if ch.is_ascii_digit() {
                self.begin(Ink::Number);
                while self.at < self.text.len()
                    && (self.cur().is_ascii_alphanumeric() || "._".contains(self.cur()))
                {
                    self.eat(1);
                }
                self.end();
            } else if is_word_start(ch) {
                self.word();
            } else if "()[],;.".contains(ch) {
                self.begin(Ink::Punctuation);
                self.eat(1);
                self.end();
            } else if "+-*/%<>=!|&^~:".contains(ch) {
                self.begin(Ink::Operator);
                self.eat(1);
                self.end();
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    // A block comment, possibly nested, possibly across lines.
    fn block(&mut self) {
        self.begin(Ink::Comment);
        self.eat(2);
        let mut depth = 1usize;
        while self.at < self.text.len() {
            if self.cur() == '/' && self.peek(1) == Some('*') {
                depth += 1;
                self.eat(2);
            } else if self.cur() == '*' && self.peek(1) == Some('/') {
                depth -= 1;
                self.eat(2);
                if depth == 0 {
                    break;
                }
            } else {
                self.eat(1);
            }
        }
        self.end();
    }

    // A quoted run opened by `quote`: a doubled quote is an escaped one, and the run may cross lines.
    fn delimited(&mut self, quote: u8) {
        self.begin(Ink::String);
        self.eat(1);
        while self.at < self.text.len() {
            if self.cur().is_ascii() && self.cur() as u8 == quote {
                if self
                    .peek(1)
                    .is_some_and(|c| c.is_ascii() && c as u8 == quote)
                {
                    self.eat(2);
                    continue;
                }
                self.eat(1);
                break;
            }
            self.eat(1);
        }
        self.end();
    }

    // A `$$`/`$tag$` body, or a `$1` positional parameter.
    fn dollar(&mut self) {
        if let Some(width) = self.dollar_open() {
            let delim = self.text[self.at..self.at + width].to_string();
            self.begin(Ink::String);
            self.eat(width);
            while self.at < self.text.len() {
                if self.text[self.at..].starts_with(&delim) {
                    self.eat(width);
                    break;
                }
                self.eat(1);
            }
            self.end();
        } else if self.peek(1).is_some_and(|c| c.is_ascii_digit()) {
            self.begin(Ink::Operator);
            self.eat(1);
            while self.at < self.text.len() && self.cur().is_ascii_digit() {
                self.eat(1);
            }
            self.end();
        } else {
            self.eat(1);
        }
    }

    // The width of a dollar delimiter opening here: `$$` or `$tag$`; none for a parameter or a lone `$`.
    fn dollar_open(&self) -> Option<usize> {
        let bytes = self.text.as_bytes();
        let mut j = self.at + 1;
        if bytes.get(j) == Some(&b'$') {
            return Some(2);
        }
        if bytes
            .get(j)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            j += 1;
            while bytes
                .get(j)
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
            {
                j += 1;
            }
            if bytes.get(j) == Some(&b'$') {
                return Some(j + 1 - self.at);
            }
        }
        None
    }

    // A bare word, stained only when it is a keyword.
    fn word(&mut self) {
        let (line, from) = (self.line, self.col);
        let start = self.at;
        while self.at < self.text.len() && is_word(self.cur()) {
            self.eat(1);
        }
        let word = self.text[start..self.at].to_ascii_lowercase();
        if KEYS.contains(&word.as_str()) {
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

fn is_word_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}
