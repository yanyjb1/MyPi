// The XML language's own staining: comments, tags and their names, attribute names and values, entities and marks.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    Painter::new(text).run()
}

// One whole text, walked char by char so a comment or a CDATA body may cross a line.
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
            if self.starts("<!--") {
                self.begin(Ink::Comment);
                self.eat(4);
                while self.at < self.chars.len() && !self.starts("-->") {
                    self.eat(1);
                }
                self.eat(3);
                self.end();
            } else if self.starts("<![CDATA[") {
                self.begin(Ink::String);
                self.eat(9);
                while self.at < self.chars.len() && !self.starts("]]>") {
                    self.eat(1);
                }
                self.eat(3);
                self.end();
            } else if self.starts("<!") || self.starts("<?") {
                self.begin(Ink::Keyword);
                while self.at < self.chars.len() && self.chars[self.at] != '>' {
                    self.eat(1);
                }
                self.eat(1);
                self.end();
            } else if self.chars[self.at] == '<' || self.chars[self.at] == '/' {
                self.tag();
            } else if self.chars[self.at] == '&' {
                self.entity();
            } else {
                self.eat(1);
            }
        }
        self.out
    }

    // One tag: its own punctuation, the name it carries, and each attribute's name and value.
    fn tag(&mut self) {
        self.punct();
        if self.chars[self.at] == '/' {
            self.punct();
        }
        self.name(Ink::Keyword);
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch == '>' {
                self.punct();
                return;
            }
            if ch == '/' && self.peek(1) == Some('>') {
                self.punct();
                continue;
            }
            if ch == '=' {
                self.begin(Ink::Operator);
                self.eat(1);
                self.end();
                continue;
            }
            if ch == '"' || ch == '\'' {
                self.begin(Ink::String);
                self.eat(1);
                while self.at < self.chars.len() && self.chars[self.at] != ch {
                    self.eat(1);
                }
                self.eat(1);
                self.end();
                continue;
            }
            if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == ':' {
                self.name(Ink::Type);
                continue;
            }
            self.eat(1);
        }
    }

    fn name(&mut self, ink: Ink) {
        let (line, from) = (self.line, self.col);
        while self.at < self.chars.len() {
            let ch = self.chars[self.at];
            if ch.is_alphanumeric() || "_-:.".contains(ch) {
                self.eat(1);
            } else {
                break;
            }
        }
        if self.line == line && self.col > from {
            self.out.push(Stained {
                line,
                from,
                to: self.col,
                ink,
            });
        }
    }

    fn entity(&mut self) {
        let (line, from) = (self.line, self.col);
        self.eat(1);
        while self.at < self.chars.len()
            && (self.chars[self.at].is_alphanumeric() || "#".contains(self.chars[self.at]))
        {
            self.eat(1);
        }
        if self.chars.get(self.at) == Some(&';') {
            self.eat(1);
        }
        if self.line == line && self.col > from {
            self.out.push(Stained {
                line,
                from,
                to: self.col,
                ink: Ink::Number,
            });
        }
    }

    fn punct(&mut self) {
        let (line, from) = (self.line, self.col);
        self.eat(1);
        self.out.push(Stained {
            line,
            from,
            to: self.col,
            ink: Ink::Punctuation,
        });
    }

    fn starts(&self, want: &str) -> bool {
        want.chars()
            .enumerate()
            .all(|(k, ch)| self.peek(k) == Some(ch))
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
        if let Some(open) = self.open.take()
            && self.line == open.line
            && self.col > open.from
        {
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
