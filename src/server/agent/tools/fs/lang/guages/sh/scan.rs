// The shell scan: comments, quotes and heredoc bodies cut out, and the words that open and close a block paired.

use crate::server::agent::tools::fs::lang::Ink;

// One literal the scan stepped over, in char units on the line it sits on.
#[derive(Clone, Copy)]
pub(super) struct Lit {
    // The 0-based line it sits on.
    pub(super) line: usize,
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) ink: Ink,
}

// One text read: its code, and the literals the code left out.
pub(super) struct Read {
    // The text with its comments, quotes and heredoc bodies blanked to spaces; every line keeps its own width.
    pub(super) code: Vec<String>,
    pub(super) lits: Vec<Lit>,
}

// One region a literal is still open inside, with what closes it.
#[derive(Clone, Copy)]
enum Kind {
    // A single-quoted body: every char is literal until its own quote.
    Single,
    // A double-quoted body: escapes hold, and a substitution inside opens a region of its own.
    Double,
    // Code inside `$( … )` or `` ` … ` ``: it closes on this char.
    Code(char),
    // The inside of `${ … }`, which holds no code of its own.
    Braced,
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
    // The literal being stepped over: the line it reached, the char it opened at, and its ink.
    open: Option<(usize, usize, Ink)>,
    ended: bool,
    // The heredocs owed from the next line, in the order their `<<` named them: the delimiter, and whether `<<-` strips its tabs.
    pending: Vec<(String, bool)>,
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
    fn keep(&mut self, n: usize) {
        for _ in 0..n {
            let Some(c) = self.peek(0) else {
                return;
            };
            self.hold(c);
        }
    }

    fn fill(&mut self) {
        while self.line.chars().count() < self.col {
            self.line.push(' ');
        }
    }

    fn begin(&mut self, ink: Ink) {
        self.open = Some((self.out.len(), self.col, ink));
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

    // Whether a `#` here begins a comment: the shell reads one only at the head of a word.
    fn fresh(&self) -> bool {
        match self.at {
            0 => true,
            at => {
                let before = self.chars[at - 1];
                before.is_whitespace() || ";&|(){}".contains(before)
            }
        }
    }

    // Step past a literal from its opening char: a quote runs to its own close, and a substitution inside opens a region of its own.
    fn quoted(&mut self, opening: char) {
        let mut stack = vec![match opening {
            '\'' => Kind::Single,
            '"' => Kind::Double,
            _ => Kind::Code(opening),
        }];
        while let Some(kind) = stack.last().copied() {
            let Some(ch) = self.peek(0) else {
                return;
            };
            match kind {
                Kind::Single => {
                    self.cut();
                    if ch == '\'' {
                        stack.pop();
                    }
                }
                Kind::Double => match ch {
                    '\\' => self.skip(2),
                    '"' => {
                        self.cut();
                        stack.pop();
                    }
                    '$' if self.peek(1) == Some('(') => {
                        self.skip(2);
                        stack.push(Kind::Code(')'));
                    }
                    '$' if self.peek(1) == Some('{') => {
                        self.skip(2);
                        stack.push(Kind::Braced);
                    }
                    '`' => {
                        self.cut();
                        stack.push(Kind::Code('`'));
                    }
                    _ => self.cut(),
                },
                Kind::Code(close) => match ch {
                    '\\' => self.skip(2),
                    '(' => {
                        self.cut();
                        stack.push(Kind::Code(')'));
                    }
                    '"' => {
                        self.cut();
                        stack.push(Kind::Double);
                    }
                    '\'' => {
                        self.cut();
                        stack.push(Kind::Single);
                    }
                    '`' => {
                        self.cut();
                        stack.push(Kind::Code('`'));
                    }
                    _ if ch == close => {
                        self.cut();
                        stack.pop();
                    }
                    _ => self.cut(),
                },
                Kind::Braced => match ch {
                    '}' => {
                        self.cut();
                        stack.pop();
                    }
                    _ => self.cut(),
                },
            }
        }
    }

    // Blank one heredoc's body, from the line after its `<<` to the delimiter's own line, that line included.
    fn skip_body(&mut self) {
        let Some((limit, tabs)) = self.pending.first().cloned() else {
            return;
        };
        while self.at < self.chars.len() {
            let mut end = self.at;
            while end < self.chars.len() && self.chars[end] != '\n' {
                end += 1;
            }
            let text: String = self.chars[self.at..end].iter().collect();
            // `<<-` strips the leading tabs of both its body and its delimiter; `<<` reads the delimiter at the line's head.
            let seen = if tabs {
                text.trim_start_matches('\t')
            } else {
                text.as_str()
            };
            let done = seen.trim_end() == limit;
            self.begin(Ink::String);
            self.skip_to_eol();
            self.end();
            self.eol();
            if done || self.at >= self.chars.len() {
                break;
            }
        }
        self.pending.remove(0);
    }

    fn finish(mut self) -> Read {
        if !self.ended && !self.chars.is_empty() {
            self.eol();
        }
        Read {
            code: self.out,
            lits: self.lits,
        }
    }
}

// Read one text; the heredocs it opens are owed from the line after the `<<` that named them.
pub(super) fn read(text: &str) -> Read {
    let mut blank = Blank {
        chars: text.chars().collect(),
        at: 0,
        col: 0,
        line: String::new(),
        out: Vec::new(),
        lits: Vec::new(),
        open: None,
        ended: text.ends_with('\n'),
        pending: Vec::new(),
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

// One block of a file: the word that opened it, the line it opened on, and the line that closed it.
#[derive(Clone, Copy)]
pub(super) struct Block {
    // `if`, `for`, `while`, `until`, `select`, `case`, or `group` for a bare `{`.
    pub(super) kind: &'static str,
    pub(super) open: usize,
    pub(super) close: usize,
}

// Every block a text opens, in the order it closes. A block the text never closed ends on its own opening line.
pub(super) fn blocks(code: &[String]) -> Vec<Block> {
    let mut stack: Vec<Block> = Vec::new();
    let mut out: Vec<Block> = Vec::new();
    for (at, line) in code.iter().enumerate() {
        // Whether the next word stands where a command would: only there may a word open or close a block.
        let mut head = true;
        for word in tokens(line) {
            if let Some(kind) = head.then(|| opener(word)).flatten() {
                stack.push(Block {
                    kind,
                    open: at,
                    close: at,
                });
                continue;
            }
            if let Some(kinds) = head.then(|| closer(word)).flatten() {
                close(&mut stack, &mut out, kinds, at);
                head = true;
                continue;
            }
            match word {
                "{" if head => {
                    stack.push(Block {
                        kind: "group",
                        open: at,
                        close: at,
                    });
                }
                "}" if head => close(&mut stack, &mut out, &["group"], at),
                ")" | ";" | "|" | "&" => head = true,
                "(" => {}
                _ => head = keeps(word),
            }
        }
    }
    for held in stack {
        out.push(Block {
            close: held.open,
            ..held
        });
    }
    out
}

// One line as words: the separators standing alone, everything else a word of its own. A brace belongs to the word it touches, so `${x}` and `{a,b}` open no block.
fn tokens(line: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let mut start: Option<usize> = None;
    for (at, ch) in line.char_indices() {
        let alone = ";|&()".contains(ch) || ("{}".contains(ch) && start.is_none());
        if !alone && !ch.is_whitespace() {
            if start.is_none() {
                start = Some(at);
            }
            continue;
        }
        if let Some(from) = start.take() {
            out.push(&line[from..at]);
        }
        if !ch.is_whitespace() {
            out.push(&line[at..at + ch.len_utf8()]);
        }
    }
    if let Some(from) = start {
        out.push(&line[from..]);
    }
    out
}

// The block a word opens, when it opens one.
fn opener(word: &str) -> Option<&'static str> {
    match word {
        "if" => Some("if"),
        "for" => Some("for"),
        "while" => Some("while"),
        "until" => Some("until"),
        "select" => Some("select"),
        "case" => Some("case"),
        _ => None,
    }
}

// The blocks a closing word ends.
fn closer(word: &str) -> Option<&'static [&'static str]> {
    match word {
        "fi" => Some(&["if"]),
        "done" => Some(&["for", "while", "until", "select"]),
        "esac" => Some(&["case"]),
        _ => None,
    }
}

// End the nearest block of one of these kinds, with every block opened inside it.
fn close(stack: &mut Vec<Block>, out: &mut Vec<Block>, kinds: &[&str], at: usize) {
    let Some(seat) = stack.iter().rposition(|held| kinds.contains(&held.kind)) else {
        return;
    };
    let mut held = stack.split_off(seat);
    let mut done = held.remove(0);
    done.close = at;
    out.push(done);
}

// Whether the word leaves the line at a command's head, so the word after it is read as one.
fn keeps(word: &str) -> bool {
    matches!(
        word,
        "then" | "do" | "else" | "elif" | "in" | "!" | "time"
    )
}

// The shell's delimiters: a comment, the quotes, an escape, arithmetic, and a heredoc's `<<`.
fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '#' if blank.fresh() => {
            blank.begin(Ink::Comment);
            blank.skip_to_eol();
            blank.end();
        }
        '\'' | '"' | '`' => {
            blank.begin(Ink::String);
            blank.cut();
            blank.quoted(c);
            blank.end();
        }
        // An escaped newline continues the command; the line count still has to move.
        '\\' if blank.peek(1) == Some('\n') => {
            blank.cut();
            blank.eol();
        }
        '\\' => blank.skip(2),
        '<' if blank.peek(1) == Some('<') => heredoc(blank),
        // Arithmetic keeps its shifts to itself: no `<<` inside it opens a body.
        '$' if blank.peek(1) == Some('(') && blank.peek(2) == Some('(') => arith(blank),
        '(' if blank.peek(1) == Some('(') => arith(blank),
        _ => return false,
    }
    true
}

// An arithmetic expression, `$(( … ))` or `(( … ))`: its own `<<` opens no body, and its text stays code.
fn arith(blank: &mut Blank) {
    let mut depth = 0i64;
    let mut seen = false;
    while let Some(c) = blank.peek(0) {
        match c {
            '(' => {
                depth += 1;
                seen = true;
            }
            ')' => depth -= 1,
            _ => {}
        }
        blank.hold(c);
        if seen && depth == 0 {
            return;
        }
    }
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