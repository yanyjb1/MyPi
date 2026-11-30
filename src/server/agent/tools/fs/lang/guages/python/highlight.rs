// The Python language's own staining: comments, strings and their prefixes, keywords, names, numbers.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words the language reserves.
const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return", "try",
    "while", "with", "yield",
];

// The string prefixes the language accepts before a quote.
const PREFIXES: &[&str] = &["b", "br", "rb", "f", "fr", "rf", "r", "u"];

// The names a reader already knows as a type.
const TYPES: &[&str] = &[
    "bool",
    "bytearray",
    "bytes",
    "complex",
    "dict",
    "float",
    "frozenset",
    "int",
    "list",
    "object",
    "set",
    "str",
    "tuple",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a triple-quoted string may cross a line.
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
            if ch == '#' {
                self.begin(Ink::Comment);
                while self.at < self.chars.len() && self.chars[self.at] != '\n' {
                    self.eat(1);
                }
                self.end();
            } else if let Some((width, raw)) = self.prefix() {
                self.string(width, raw);
            } else if ch == '"' || ch == '\'' {
                self.string(0, false);
            } else if ch.is_ascii_digit() {
                self.begin(Ink::Number);
                self.number();
                self.end();
            } else if ch.is_alphanumeric() || ch == '_' {
                self.word();
            } else if "@".contains(ch) {
                self.begin(Ink::Keyword);
                self.eat(1);
                self.end();
            } else if "+-*/%=<>!&|^~".contains(ch) {
                self.begin(Ink::Operator);
                while self.at < self.chars.len() && "+-*/%=<>!&|^~".contains(self.chars[self.at]) {
                    self.eat(1);
                }
                self.end();
            } else if "()[]{},;:.".contains(ch) {
                self.begin(Ink::Punctuation);
                self.eat(1);
                self.end();
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    // How many chars of a string prefix stand here, and whether it declares its escapes raw, when a quote follows.
    fn prefix(&self) -> Option<(usize, bool)> {
        let mut text = String::new();
        for k in 0..3 {
            let ch = self.peek(k)?;
            if !ch.is_ascii_alphabetic() {
                break;
            }
            text.push(ch.to_ascii_lowercase());
            if PREFIXES.contains(&text.as_str()) && matches!(self.peek(k + 1), Some('"' | '\'')) {
                return Some((k + 1, text.contains('r')));
            }
        }
        None
    }

    // A string opening after `lead` prefix chars: its own quote, three of them when it is a triple.
    fn string(&mut self, lead: usize, raw: bool) {
        self.begin(Ink::String);
        self.eat(lead);
        let Some(quote) = self.chars.get(self.at).copied() else {
            self.end();
            return;
        };
        let triple = self.peek(1) == Some(quote) && self.peek(2) == Some(quote);
        self.eat(if triple { 3 } else { 1 });
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch == '\\' && !raw {
                self.eat(2);
                continue;
            }
            if ch == quote {
                if triple {
                    if self.peek(1) == Some(quote) && self.peek(2) == Some(quote) {
                        self.eat(3);
                        break;
                    }
                    self.eat(1);
                    continue;
                }
                self.eat(1);
                break;
            }
            if ch == '\n' && !triple {
                break;
            }
            self.eat(1);
        }
        self.end();
    }

    fn number(&mut self) {
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            let sign = (ch == '+' || ch == '-') && self.last() == Some('e');
            if ch.is_alphanumeric() || ch == '_' || ch == '.' || sign {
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
            && (self.chars[self.at].is_alphanumeric() || self.chars[self.at] == '_')
        {
            text.push(self.chars[self.at]);
            self.eat(1);
        }
        let ink = if KEYWORDS.contains(&text.as_str()) {
            Ink::Keyword
        } else if self.ahead() == Some('(') {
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

    // The char just consumed, for a number's exponent sign.
    fn last(&self) -> Option<char> {
        self.at
            .checked_sub(1)
            .and_then(|at| self.chars.get(at).copied())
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
