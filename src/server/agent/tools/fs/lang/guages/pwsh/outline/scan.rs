// The PowerShell scan: comments, strings and subexpressions cut out, each keeping its width as blanks.

use crate::server::agent::tools::fs::lang::Ink;

// One literal the scan stepped over, in char units on the line it sits on.
#[derive(Clone, Copy)]
pub(crate) struct Lit {
    // The 0-based line it sits on.
    pub(crate) line: usize,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) ink: Ink,
}

// One `$( … )` subexpression read here: the line and char column its body opens at, and the raw body a stainer reads again.
pub(crate) struct Sub {
    // The 0-based line the `$` sits on.
    pub(crate) line: usize,
    // The 0-based char column the body's first char sits at.
    pub(crate) col: usize,
    pub(crate) body: String,
}

// One text read: its code, the literals the code left out, and the subexpressions whose bodies are read again.
pub(crate) struct Read {
    // The text with its comments, strings and subexpressions blanked to spaces; every line keeps its own width.
    pub(crate) code: Vec<String>,
    pub(crate) lits: Vec<Lit>,
    pub(crate) subs: Vec<Sub>,
}

// One text being blanked: a literal leaves its own width standing as spaces, so a line's chars map to its columns.
struct Blank {
    chars: Vec<char>,
    at: usize,
    // How many chars of the current line are spent: where the next code char stands in it.
    col: usize,
    line: String,
    out: Vec<String>,
    lits: Vec<Lit>,
    // The literal being stepped over: the line it opened on, the char it opened at, and its ink.
    open: Option<(usize, usize, Ink)>,
    ended: bool,
    // The subexpressions read at this level, whose bodies the stainer reads again.
    subs: Vec<Sub>,
    // Whether a literal is painted here; a subexpression body is blanked and read again, so it clears this.
    record: bool,
}

impl Blank {
    // The character `k` ahead; a word that looks past the current one reads it here.
    fn peek(&self, k: usize) -> Option<char> {
        self.chars.get(self.at + k).copied()
    }

    // Step one char past, inside a literal: a newline there ends the literal's segment and opens the next.
    fn cut(&mut self) {
        if self.at >= self.chars.len() {
            return;
        }
        if self.chars[self.at] == '\n' {
            self.eol();
        } else {
            self.at += 1;
            self.col += 1;
        }
    }

    fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.cut();
        }
    }

    // One char of code, the blanks of a literal before it filled in.
    fn hold(&mut self, c: char) {
        self.fill();
        self.line.push(c);
        self.at += 1;
        self.col += 1;
    }

    // `n` chars of code, kept as the text spells them.

    fn fill(&mut self) {
        while self.line.chars().count() < self.col {
            self.line.push(' ');
        }
    }

    fn begin(&mut self, ink: Ink) {
        if self.record {
            self.open = Some((self.out.len(), self.col, ink));
        }
    }

    // The literal ends here, on the line it reached.
    fn end(&mut self) {
        self.fill();
        let Some((line, from, ink)) = self.open.take() else {
            return;
        };
        if line == self.out.len() && self.col > from {
            self.lits.push(Lit {
                line,
                from,
                to: self.col,
                ink,
            });
        }
    }

    // The line ends: an open literal closes its own segment here and opens the next line's.
    fn eol(&mut self) {
        self.fill();
        if let Some((line, from, ink)) = self.open
            && line == self.out.len()
        {
            if self.col > from {
                self.lits.push(Lit {
                    line,
                    from,
                    to: self.col,
                    ink,
                });
            }
            self.open = Some((line + 1, 0, ink));
        }
        self.out.push(std::mem::take(&mut self.line));
        self.at += 1;
        self.col = 0;
    }

    fn skip_to_eol(&mut self) {
        while self.at < self.chars.len() && self.chars[self.at] != '\n' {
            self.at += 1;
            self.col += 1;
        }
    }

    // Paint and blank a block comment whole, from `<#` to the `#>` that closes it.
    fn block(&mut self) {
        self.begin(Ink::Comment);
        self.skip(2);
        while let Some(c) = self.peek(0) {
            if c == '#' && self.peek(1) == Some('>') {
                self.skip(2);
                break;
            }
            self.cut();
        }
        self.end();
    }

    // Paint and blank a single-quoted body, its quotes included.
    fn single(&mut self) {
        self.begin(Ink::String);
        self.cut();
        while let Some(c) = self.peek(0) {
            if c == '\'' && self.peek(1) == Some('\'') {
                self.skip(2);
                continue;
            }
            self.cut();
            if c == '\'' {
                break;
            }
        }
        self.end();
    }

    // Paint and blank a double-quoted body; a variable keeps a span of its own and a subexpression body is read again.
    fn double(&mut self) {
        self.begin(Ink::String);
        self.cut();
        while let Some(c) = self.peek(0) {
            match c {
                '`' => self.skip(2),
                '"' if self.peek(1) == Some('"') => self.skip(2),
                '"' => {
                    self.cut();
                    break;
                }
                '$' if self.peek(1) == Some('(') => {
                    self.end();
                    self.substitution();
                    self.begin(Ink::String);
                }
                '$' if self.peek(1) == Some('{') => {
                    self.end();
                    self.brace();
                    self.begin(Ink::String);
                }
                '$' => {
                    self.end();
                    self.bare();
                    self.begin(Ink::String);
                }
                _ => self.cut(),
            }
        }
        self.end();
    }

    // Paint one `$name` or `$scope:name` reference, its `$` included, as a keyword.
    fn bare(&mut self) {
        self.begin(Ink::Keyword);
        self.cut();
        while let Some(c) = self.peek(0) {
            let scoped = c == ':'
                && self
                    .peek(1)
                    .is_some_and(|next| next.is_alphanumeric() || next == '_');
            if c.is_alphanumeric() || "_?$^".contains(c) || scoped {
                self.cut();
            } else {
                break;
            }
        }
        self.end();
    }

    // Paint and blank a `${…}` reference whole: its `:` and `#` hold no comment and open no body.
    fn brace(&mut self) {
        self.begin(Ink::Keyword);
        self.skip(2);
        let mut depth = 1i64;
        while let Some(c) = self.peek(0) {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                '`' => {
                    self.skip(2);
                    continue;
                }
                _ => {}
            }
            self.cut();
            if depth == 0 {
                break;
            }
        }
        self.end();
    }

    // A `$( … )` subexpression: its delimiters painted, its body blanked, and the body recorded for the stainer to read again unless an enclosing body already carries it.
    fn substitution(&mut self) {
        let recording = self.record;
        let line = self.out.len();
        let col = self.col;
        self.begin(Ink::Keyword);
        self.skip(2);
        self.end();
        let body_start = self.at;
        self.record = false;
        let mut depth = 0i64;
        while let Some(c) = self.peek(0) {
            match c {
                '`' => {
                    self.skip(2);
                    continue;
                }
                '\'' => {
                    self.single();
                    continue;
                }
                '"' => {
                    self.double();
                    continue;
                }
                '(' => depth += 1,
                ')' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.cut();
        }
        let body: String = self.chars[body_start..self.at].iter().collect();
        self.record = recording;
        self.begin(Ink::Keyword);
        self.skip(1);
        self.end();
        if recording {
            self.subs.push(Sub {
                line,
                col: col + 2,
                body,
            });
        }
    }

    // Blank one here-string's body, from the line after its opener up to and including the line its terminator sits on.
    fn here(&mut self, quote: char) {
        self.begin(Ink::String);
        self.skip_to_eol();
        self.end();
        if self.at >= self.chars.len() {
            return;
        }
        self.eol();
        while self.at < self.chars.len() {
            let mut end = self.at;
            while end < self.chars.len() && self.chars[end] != '\n' {
                end += 1;
            }
            let text: String = self.chars[self.at..end].iter().collect();
            let done = text.chars().next() == Some(quote) && text.chars().nth(1) == Some('@');
            self.begin(Ink::String);
            self.skip_to_eol();
            self.end();
            if self.at >= self.chars.len() {
                break;
            }
            self.eol();
            if done {
                break;
            }
        }
    }

    fn finish(mut self) -> Read {
        if !self.ended && !self.chars.is_empty() {
            self.eol();
        }
        Read {
            code: self.out,
            lits: self.lits,
            subs: self.subs,
        }
    }
}

// Read one text; the here-strings it opens are owed from the line after the `@"` or `@'` that named them.
pub(crate) fn read(text: &str) -> Read {
    let mut blank = Blank {
        chars: text.chars().collect(),
        at: 0,
        col: 0,
        line: String::new(),
        out: Vec::new(),
        lits: Vec::new(),
        open: None,
        ended: text.ends_with('\n'),
        subs: Vec::new(),
        record: true,
    };
    while let Some(c) = blank.peek(0) {
        if c == '\n' {
            blank.eol();
            continue;
        }
        if token(&mut blank, c) {
            continue;
        }
        blank.hold(c);
    }
    blank.finish()
}

// The PowerShell delimiters: a line comment, a block comment, the strings, a here-string, a subexpression and an escape.
fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '#' => {
            blank.begin(Ink::Comment);
            blank.skip_to_eol();
            blank.end();
        }
        '<' if blank.peek(1) == Some('#') => {
            blank.block();
        }
        '\'' => {
            blank.single();
        }
        '"' => {
            blank.double();
        }
        // A here-string opens with `@"` or `@'` at a line head and owes a body from the next line.
        '@' if blank.peek(1) == Some('"') || blank.peek(1) == Some('\'') => {
            let quote = blank.peek(1).unwrap_or('"');
            blank.here(quote);
        }
        '$' if blank.peek(1) == Some('(') => {
            blank.substitution();
        }
        '$' if blank.peek(1) == Some('{') => {
            blank.brace();
        }
        // A backtick escapes the next char; an escaped newline continues the line, and the line count still has to move.
        '`' if blank.peek(1) == Some('\n') => {
            blank.cut();
            blank.eol();
        }
        '`' => blank.skip(2),
        _ => return false,
    }
    true
}
