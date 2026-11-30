// The shell scan: comments, quotes and heredoc bodies cut out, and the words that open and close a block paired.
// The shell sorter: which lines are key, what each piece is, and where its body ends.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Ink, Line, Table};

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
    // The stack depth a substitution inside a double quote returns to: at it, the string resumes.
    resume: Option<usize>,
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

    // A substitution inside a double quote is no string: its own span starts here, and the string resumes once the stack falls back to `depth`.
    fn mark(&mut self, depth: usize) {
        self.end();
        self.begin(Ink::Keyword);
        self.resume = Some(depth);
    }

    // The substitution ends: its own span closes and the string it sat in starts again.
    fn unmark(&mut self) {
        self.end();
        if self.at < self.chars.len() {
            self.begin(Ink::String);
        }
        self.resume = None;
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
                        self.mark(stack.len() + 1);
                        self.skip(2);
                        stack.push(Kind::Code(')'));
                    }
                    '$' if self.peek(1) == Some('{') => {
                        self.mark(stack.len() + 1);
                        self.skip(2);
                        stack.push(Kind::Braced);
                    }
                    '$' => {
                        // A bare variable runs to its last name char, and `$?` and `$1` are one char wide.
                        self.mark(stack.len());
                        self.cut();
                        let from = self.at;
                        while self
                            .peek(0)
                            .is_some_and(|c| c.is_alphanumeric() || c == '_')
                        {
                            self.cut();
                        }
                        if self.at == from {
                            self.cut();
                        }
                        self.unmark();
                    }
                    '`' => {
                        self.mark(stack.len() + 1);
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
            // A substitution inside a double quote has ended: the string it sat in resumes here.
            if let Some(depth) = self.resume
                && stack.len() < depth
            {
                self.unmark();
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
        resume: None,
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
    matches!(word, "then" | "do" | "else" | "elif" | "in" | "!" | "time")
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

// The suffixes this sorter answers to: a POSIX script, and the two shells whose structure it reads alike.
pub(crate) const SUFFIXES: &[&str] = &["sh", "bash", "zsh"];

// The dialect a text asks for: the interpreter its own first line names, and POSIX where a script claims none. A suffix names no dialect, since most `.sh` files are bash in fact.
pub(super) fn dialect(text: &str) -> Dialect {
    let head = text.lines().next().unwrap_or("").trim_start();
    let Some(rest) = head.strip_prefix("#!") else {
        return Dialect::Sh;
    };
    match interpreter(rest.split_whitespace()) {
        "bash" => Dialect::Bash,
        "zsh" => Dialect::Zsh,
        _ => Dialect::Sh,
    }
}

// The interpreter a shebang names: its first word that is no flag, with `env` and the flags it carries stepped over.
fn interpreter<'a>(words: impl Iterator<Item = &'a str>) -> &'a str {
    let mut behind = false;
    for word in words.filter(|word| !word.starts_with('-')) {
        let name = word.rsplit('/').next().unwrap_or(word);
        if behind || name != "env" {
            return name;
        }
        behind = true;
    }
    ""
}

// The three dialects a shell text may ask for. They are no chain of supersets: each reads most of the others' scripts, and none of them reads all.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    Sh,
    Bash,
    Zsh,
}

impl Dialect {
    // The program that reads this dialect.
    pub(super) fn interpreter(self) -> &'static str {
        match self {
            Dialect::Sh => "sh",
            Dialect::Bash => "bash",
            Dialect::Zsh => "zsh",
        }
    }

    // The dialect's own name under shfmt.
    pub(super) fn shfmt(self) -> &'static str {
        match self {
            Dialect::Sh => "posix",
            Dialect::Bash => "bash",
            Dialect::Zsh => "zsh",
        }
    }

    // The dialect's own name under shellcheck; `None` for the one it has no dialect for.
    pub(super) fn shellcheck(self) -> Option<&'static str> {
        match self {
            Dialect::Sh => Some("sh"),
            Dialect::Bash => Some("bash"),
            Dialect::Zsh => None,
        }
    }
}

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let read = read(text);
    let blocks = blocks(&read.code);
    let mut table = Table::new(raw.len(), &LANGUAGE);
    pieces(&raw, &read.code, &blocks, &mut table);
    hats(&raw, &read, &mut table);
    control(&blocks, &mut table);
    table
}

// Every function: the line it opens on, the line its body closes on, and the name it binds.
fn pieces(raw: &[&str], code: &[String], blocks: &[Block], table: &mut Table) {
    for (at, line) in code.iter().enumerate() {
        let Some(name) = head_of(line) else {
            continue;
        };
        // A body written on a later line still belongs to this head; one with no brace at all is the one command after it.
        let Some(open) = brace_at(code, at) else {
            table.span(at, at, Some(format!("{name} fn")), Some(name));
            continue;
        };
        let close = blocks
            .iter()
            .filter(|block| block.kind == "group" && block.open == open)
            .map(|block| block.close)
            .max()
            .unwrap_or(open);
        let exact = header(raw, at, open);
        table.span(at, close, Some(format!("{name} fn")), Some(exact));
    }
}

// Comment runs: their first and last lines are key, whatever they hold. A line whose code is blank and whose text carries a comment is one; a heredoc's body is a string, not a note.
fn hats(raw: &[&str], read: &Read, table: &mut Table) {
    let n = raw.len();
    let note = |at: usize| {
        read.lits
            .iter()
            .any(|lit| lit.line == at && matches!(lit.ink, Ink::Comment))
            && read.code.get(at).is_none_or(|code| code.trim().is_empty())
            && raw
                .get(at)
                .is_some_and(|line| line.trim_start().starts_with('#'))
    };
    let mut at = 0;
    while at < n {
        if !note(at) {
            at += 1;
            continue;
        }
        let start = at;
        let mut end = at;
        let mut probe = at + 1;
        while probe < n && note(probe) {
            end = probe;
            probe += 1;
        }
        // A run that owns nothing is a note to the reader, and gets no number — except at the file's own head, which a change can name.
        if start == 0 || (end + 1 < n && !raw[end + 1].trim().is_empty()) {
            table.span(start, end, None, None);
        }
        at = end + 1;
    }
}

// A long function's own blocks: the branches, loops and groups of its body.
fn control(blocks: &[Block], table: &mut Table) {
    let long: Vec<(usize, usize)> = table
        .pieces()
        .into_iter()
        .filter(|(_, line)| shape(line) == Some("fn"))
        .filter_map(|(at, _)| table.end(at).map(|end| (at, end)))
        .collect();
    for (head, close) in long {
        if close <= head + LONG {
            continue;
        }
        for block in blocks {
            if block.open <= head || block.open >= close || table.key(block.open) {
                continue;
            }
            table.span(block.open, block.close.min(close), None, None);
        }
    }
}

// The name a line defines as a function; `None` when the line defines none.
fn head_of(line: &str) -> Option<String> {
    let text = line.trim_start();
    let rest = match text.strip_prefix("function") {
        Some(rest) if rest.starts_with([' ', '\t']) => rest.trim_start(),
        _ => text,
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || "_-.:+@".contains(*c))
        .collect();
    if name.is_empty() {
        return None;
    }
    let tail = rest[name.len()..].trim_start();
    let parens = tail.starts_with("()");
    let keyword = rest.len() < text.len();
    if parens || (keyword && (tail.is_empty() || tail.starts_with('{'))) {
        Some(name)
    } else {
        None
    }
}

// The line the body's brace opens on: this one when it stands here, else the first line of code after the head that opens with one.
fn brace_at(code: &[String], at: usize) -> Option<usize> {
    if code[at].contains('{') {
        return Some(at);
    }
    let mut line = at + 1;
    while let Some(text) = code.get(line) {
        let text = text.trim();
        if text.is_empty() {
            line += 1;
            continue;
        }
        return text.starts_with('{').then_some(line);
    }
    None
}

// A function's own header, folded over the lines it continues onto, the body's opener behind it.
fn header(raw: &[&str], head: usize, open: usize) -> String {
    let mut text = String::new();
    for line in raw.iter().take(open + 1).skip(head) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line);
    }
    let text = text.trim();
    for tail in ["{}", "{"] {
        if let Some(rest) = text.strip_suffix(tail) {
            return rest.trim_end().to_string();
        }
    }
    text.to_string()
}

// The kind of piece a line opens: a function, in this language's own word for it.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| *word == "fn")
}

// The name a piece binds, read back from the label `shape` was handed.
pub(super) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let name = label.rsplit_once(' ')?.0;
    (!name.is_empty()).then_some(name)
}
