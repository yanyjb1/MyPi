// The CP language's own staining: comments, quotes and raw strings, keywords, calls, known types and marks.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words the language reserves, both halves together.
const KEYWORDS: &[&str] = &[
    "alignas",
    "auto",
    "break",
    "case",
    "catch",
    "class",
    "concept",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "const_cast",
    "continue",
    "co_await",
    "co_return",
    "co_yield",
    "decltype",
    "default",
    "delete",
    "do",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "nullptr",
    "operator",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "using",
    "virtual",
    "volatile",
    "while",
];

// The names both halves already declare for themselves.
const TYPES: &[&str] = &[
    "bool", "char", "char16_t", "char32_t", "char8_t", "double", "float", "int", "long", "short",
    "signed", "size_t", "std", "string", "unsigned", "void", "wchar_t",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a block comment may cross a line.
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
            if ch == '/' && self.peek(1) == Some('/') {
                self.begin(Ink::Comment);
                while self.at < self.chars.len() && self.chars[self.at] != '\n' {
                    self.eat(1);
                }
                self.end();
            } else if ch == '/' && self.peek(1) == Some('*') {
                self.begin(Ink::Comment);
                self.eat(2);
                while self.at < self.chars.len() {
                    if self.chars[self.at] == '*' && self.peek(1) == Some('/') {
                        self.eat(2);
                        break;
                    }
                    self.eat(1);
                }
                self.end();
            } else if let Some(width) = self.raw() {
                self.begin(Ink::String);
                self.eat(width);
                let mark = self.peek(1);
                self.eat(1);
                while self.at < self.chars.len() {
                    if self.chars[self.at] == ')' && self.peek(1) == mark {
                        self.eat(2);
                        if mark == Some('"') {
                            self.eat(1);
                        }
                        break;
                    }
                    self.eat(1);
                }
                self.end();
            } else if ch == '#' {
                self.begin(Ink::Keyword);
                while self.at < self.chars.len() && self.chars[self.at] != '\n' {
                    self.eat(1);
                }
                self.end();
            } else if ch == '"' || ch == '\'' {
                self.begin(Ink::String);
                self.eat(1);
                self.quoted(ch);
                self.end();
            } else if ch.is_ascii_digit() {
                self.begin(Ink::Number);
                self.number();
                self.end();
            } else if ch.is_alphanumeric() || ch == '_' {
                self.word();
            } else if "+-*/%=<>!&|^~".contains(ch) {
                self.begin(Ink::Operator);
                while self.at < self.chars.len() && "+-*/%=<>!&|^~".contains(self.chars[self.at]) {
                    self.eat(1);
                }
                self.end();
            } else if "()[]{},;:.#?".contains(ch) {
                self.begin(Ink::Punctuation);
                self.eat(1);
                self.end();
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    // How many chars an `R"…( … )…"` raw string opens with, when one starts here.
    fn raw(&self) -> Option<usize> {
        for lead in ["R\"", "u8R\"", "LR\"", "uR\"", "UR\""] {
            let hit = lead
                .chars()
                .enumerate()
                .all(|(k, want)| self.peek(k) == Some(want));
            if hit {
                return Some(lead.chars().count());
            }
        }
        None
    }

    fn quoted(&mut self, close: char) {
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch == '\\' {
                self.eat(2);
                continue;
            }
            if ch == close || ch == '\n' {
                self.eat(1);
                return;
            }
            self.eat(1);
        }
    }

    fn number(&mut self) {
        let mut last = '\0';
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch.is_alphanumeric() || ch == '_' || ch == '\'' {
                last = ch;
                self.eat(1);
            } else if ch == '.' {
                self.eat(1);
                last = ch;
            } else if (ch == '+' || ch == '-')
                && (last == 'e' || last == 'E' || last == 'p' || last == 'P')
            {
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
