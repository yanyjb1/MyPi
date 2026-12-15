// The shell scan: comments, quotes, heredocs and command substitutions cut out, each keeping its width as blanks.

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

// One command substitution read here: where its body opens, and the raw body a stainer reads again.
pub(crate) struct Sub {
    // The 0-based line the opener sits on.
    pub(crate) line: usize,
    // The 0-based char column the body's first char sits at.
    pub(crate) col: usize,
    pub(crate) body: String,
}

// The code view of one text: comments, quotes, heredocs and substitutions blanked to spaces, every line its own width as slices of one buffer.
pub(crate) struct Code {
    code: String,
    spans: Vec<(usize, usize)>,
}

impl Code {
    // The code of one line by its 0-based index.
    pub(crate) fn at(&self, i: usize) -> &str {
        self.spans.get(i).map_or("", |&(a, b)| &self.code[a..b])
    }

    // How many lines the text holds.
    pub(crate) fn len(&self) -> usize {
        self.spans.len()
    }
}

// One text read: its code, the literals the code left out, and the substitutions whose bodies are read again.
pub(crate) struct Read {
    pub(crate) code: Code,
    pub(crate) lits: Vec<Lit>,
    pub(crate) subs: Vec<Sub>,
}

impl Read {
    // The literals of one line, left to right.
    pub(crate) fn lit_slice(&self, i: usize) -> &[Lit] {
        let lo = self.lits.partition_point(|lit| lit.line < i);
        let hi = self.lits.partition_point(|lit| lit.line <= i);
        &self.lits[lo..hi]
    }
}

// One text being blanked: a `&str` cursor over the source, and one running buffer of its code.
struct Blank<'a> {
    text: &'a str,
    at: usize,
    // How many chars of the current line are spent: the line buffer's own length.
    col: usize,
    line: String,
    code: String,
    spans: Vec<(usize, usize)>,
    lits: Vec<Lit>,
    // The literal being stepped over: the line it reached, the char it opened at, and its ink.
    open: Option<(usize, usize, Ink)>,
    ended: bool,
    // The heredocs owed from the next line, in the order their `<<` named them: the delimiter, and whether `<<-` strips its tabs.
    pending: Vec<(String, bool)>,
    // The command substitutions read at this level, whose bodies the stainer reads again.
    subs: Vec<Sub>,
    // Whether a literal is painted here; a command body is blanked and read again, so it clears this.
    record: bool,
}

impl<'a> Blank<'a> {
    // The character `k` ahead; a word that looks past the current one reads it here.
    fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    // Step one char past, inside a literal: a newline there ends the literal's segment and opens the next.
    fn cut(&mut self) {
        let Some(c) = self.peek(0) else {
            return;
        };
        if c == '\n' {
            self.eol();
        } else {
            self.blank(c);
        }
    }

    fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.cut();
        }
    }

    // `n` chars of code, kept as the text spells them.
    fn keep(&mut self, n: usize) {
        for _ in 0..n {
            let Some(c) = self.peek(0) else {
                return;
            };
            self.hold(c);
        }
    }

    // One char of code, kept as the text spells it.
    fn hold(&mut self, c: char) {
        self.line.push(c);
        self.at += c.len_utf8();
        self.col += 1;
    }

    // One char of a literal, kept as a blank of its own width.
    fn blank(&mut self, c: char) {
        self.line.push(' ');
        self.at += c.len_utf8();
        self.col += 1;
    }

    fn begin(&mut self, ink: Ink) {
        if self.record {
            self.open = Some((self.spans.len(), self.col, ink));
        }
    }

    // The literal ends here, on the line it reached.
    fn end(&mut self) {
        let Some((line, from, ink)) = self.open.take() else {
            return;
        };
        if line == self.spans.len() && self.col > from {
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
        if let Some((line, from, ink)) = self.open
            && line == self.spans.len()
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
        let start = self.code.len();
        self.code.push_str(&std::mem::take(&mut self.line));
        self.spans.push((start, self.code.len()));
        self.at += 1;
        self.col = 0;
    }

    fn skip_to_eol(&mut self) {
        while let Some(c) = self.peek(0) {
            if c == '\n' {
                break;
            }
            self.blank(c);
        }
    }

    // Whether a `#` here begins a comment: the shell reads one only at the head of a word.
    fn fresh(&self) -> bool {
        match self.at {
            0 => true,
            at => {
                let before = self.text[..at].chars().next_back().unwrap_or('\0');
                before.is_whitespace() || ";&|(){}".contains(before)
            }
        }
    }

    // Paint and blank a single-quoted body, its quotes included.
    fn single(&mut self) {
        self.begin(Ink::String);
        self.cut();
        while let Some(c) = self.peek(0) {
            self.cut();
            if c == '\'' {
                break;
            }
        }
        self.end();
    }

    // Paint and blank an ANSI-C `$'…'` body, its escapes held, as one string.
    fn ansi(&mut self) {
        self.begin(Ink::String);
        self.skip(2);
        while let Some(c) = self.peek(0) {
            match c {
                '\\' => self.skip(2),
                '\'' => {
                    self.cut();
                    break;
                }
                _ => self.cut(),
            }
        }
        self.end();
    }

    // Paint and blank a double-quoted body; a substitution inside it keeps a span of its own and is read again.
    fn double(&mut self) {
        self.begin(Ink::String);
        self.cut();
        while let Some(c) = self.peek(0) {
            match c {
                '\\' => self.skip(2),
                '"' => {
                    self.cut();
                    break;
                }
                '$' if self.peek(1) == Some('(') && self.peek(2) == Some('(') => {
                    self.end();
                    self.arith(3);
                    self.begin(Ink::String);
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
                '`' => {
                    self.end();
                    self.substitution();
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

    // Paint one `$name` or `$@` reference, its `$` included, as a variable.
    fn bare(&mut self) {
        self.begin(Ink::Variable);
        self.cut();
        match self.peek(0) {
            Some(c) if c.is_alphanumeric() || c == '_' => {
                while self
                    .peek(0)
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    self.cut();
                }
            }
            Some(c) if "@*#?!-$".contains(c) => self.cut(),
            _ => {}
        }
        self.end();
    }

    // Paint and blank a `${…}` reference whole: its `#`, `%` and `:` hold no comment and open no body.
    fn brace(&mut self) {
        self.begin(Ink::Variable);
        self.skip(2);
        let mut depth = 1i64;
        while let Some(c) = self.peek(0) {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                '\\' => {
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

    // Paint and blank an arithmetic expression whole: `$(( … ))` or `(( … ))`, its two closing parens owed.
    fn arith(&mut self, opener: usize) {
        self.begin(Ink::Keyword);
        self.skip(opener);
        let mut depth = 2i64;
        while let Some(c) = self.peek(0) {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                '\\' => {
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

    // A `$( … )` or `` ` … ` `` substitution: its delimiters painted, its body blanked, and the body recorded for the stainer to read again unless an enclosing body already carries it.
    fn substitution(&mut self) {
        let recording = self.record;
        let line = self.spans.len();
        let col = self.col;
        let (open, close) = if self.peek(0) == Some('`') {
            (1usize, '`')
        } else {
            (2usize, ')')
        };
        self.begin(Ink::Keyword);
        self.skip(open);
        self.end();
        let body_start = self.at;
        self.record = false;
        let mut depth = 0i64;
        while let Some(c) = self.peek(0) {
            match c {
                '\\' => {
                    self.skip(2);
                    continue;
                }
                _ if close == '`' && c == '`' => break,
                '\'' => {
                    self.single();
                    continue;
                }
                '"' => {
                    self.double();
                    continue;
                }
                '`' if close == ')' => {
                    self.substitution();
                    continue;
                }
                '(' if close == ')' => depth += 1,
                ')' if close == ')' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.cut();
        }
        let body = self.text[body_start..self.at].to_string();
        self.record = recording;
        self.begin(Ink::Keyword);
        self.skip(1);
        self.end();
        if recording {
            self.subs.push(Sub {
                line,
                col: col + open,
                body,
            });
        }
    }

    // Blank one heredoc's body, from the line after its `<<` to the delimiter's own line, that line included.
    fn skip_body(&mut self) {
        let Some((limit, tabs)) = self.pending.first().cloned() else {
            return;
        };
        while self.at < self.text.len() {
            let mut end = self.at;
            while end < self.text.len() && self.text.as_bytes()[end] != b'\n' {
                end += 1;
            }
            let text = &self.text[self.at..end];
            // `<<-` strips the leading tabs of both its body and its delimiter; `<<` reads the delimiter at the line's head.
            let seen = if tabs {
                text.trim_start_matches('\t')
            } else {
                text
            };
            let done = seen.trim_end() == limit;
            self.begin(Ink::String);
            self.skip_to_eol();
            self.end();
            if self.at >= self.text.len() {
                break;
            }
            self.eol();
            if done {
                break;
            }
        }
        self.pending.remove(0);
    }

    fn finish(mut self) -> Read {
        if !self.ended && !self.text.is_empty() {
            let start = self.code.len();
            self.code.push_str(&std::mem::take(&mut self.line));
            self.spans.push((start, self.code.len()));
        }
        Read {
            code: Code {
                code: self.code,
                spans: self.spans,
            },
            lits: self.lits,
            subs: self.subs,
        }
    }
}

// Read one text; the heredocs it opens are owed from the line after the `<<` that named them.
pub(crate) fn read(text: &str) -> Read {
    let mut blank = Blank {
        text,
        at: 0,
        col: 0,
        line: String::new(),
        code: String::with_capacity(text.len()),
        spans: Vec::new(),
        lits: Vec::new(),
        open: None,
        ended: text.ends_with('\n'),
        pending: Vec::new(),
        subs: Vec::new(),
        record: true,
    };
    while let Some(c) = blank.peek(0) {
        if c == '\n' {
            blank.eol();
            while !blank.pending.is_empty() {
                blank.skip_body();
            }
            continue;
        }
        if token(&mut blank, c) {
            continue;
        }
        blank.hold(c);
    }
    blank.finish()
}

// The shell's delimiters: a comment, the quotes, a substitution, an escape, arithmetic, and a heredoc's `<<`.
fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '#' if blank.fresh() => {
            blank.begin(Ink::Comment);
            blank.skip_to_eol();
            blank.end();
        }
        '\'' => {
            blank.single();
        }
        '"' => {
            blank.double();
        }
        '`' => {
            blank.substitution();
        }
        '$' if blank.peek(1) == Some('\'') => {
            blank.ansi();
        }
        '$' if blank.peek(1) == Some('(') && blank.peek(2) == Some('(') => {
            blank.arith(3);
        }
        '$' if blank.peek(1) == Some('(') => {
            blank.substitution();
        }
        '$' if blank.peek(1) == Some('{') => {
            blank.brace();
        }
        // An escaped newline continues the command; the line count still has to move.
        '\\' if blank.peek(1) == Some('\n') => {
            blank.cut();
            blank.eol();
        }
        '\\' => blank.skip(2),
        '<' if blank.peek(1) == Some('<') => heredoc(blank),
        '(' if blank.peek(1) == Some('(') => blank.arith(2),
        _ => return false,
    }
    true
}

// A redirection's own words: `<<EOF` and `<<-EOF` owe a body, and `<<<` is a herestring with none. The redirection stays in the code, so a reader still sees where it was written.
fn heredoc(blank: &mut Blank) {
    if blank.peek(2) == Some('<') {
        blank.keep(3);
        return;
    }
    let mut k = 2;
    let tabs = blank.peek(k) == Some('-');
    if tabs {
        k += 1;
    }
    while blank.peek(k).is_some_and(|c| c == ' ' || c == '\t') {
        k += 1;
    }
    let quote = match blank.peek(k) {
        Some(q @ ('\'' | '"')) => {
            k += 1;
            Some(q)
        }
        _ => None,
    };
    let mut word = String::new();
    while let Some(c) = blank.peek(k) {
        if Some(c) == quote {
            k += 1;
            break;
        }
        if quote.is_none() && c == '\\' {
            if let Some(next) = blank.peek(k + 1) {
                word.push(next);
                k += 2;
                continue;
            }
            break;
        }
        if quote.is_none() && !(c.is_alphanumeric() || "_-.".contains(c)) {
            break;
        }
        word.push(c);
        k += 1;
    }
    blank.keep(k);
    if !word.is_empty() {
        blank.pending.push((word, tabs));
    }
}
