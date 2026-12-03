// The CP scan: a cursor and a line buffer, driven by the delimiters CP calls comments and literals.
// The CP sorter: which lines are key, what each piece is, and where it ends. One grammar for both halves: C's code is the part of C++ that parses most simply.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The code view of one text: comments and literals blanked to spaces, code kept, its lines as slices of one buffer.
pub(super) struct Code {
    code: String,
    spans: Vec<(usize, usize)>,
}

impl Code {
    // Every line in order, and how many there are.
    pub(super) fn lines(&self) -> (impl Iterator<Item = &str>, usize) {
        (
            self.spans.iter().map(|&(a, b)| &self.code[a..b]),
            self.spans.len(),
        )
    }

    // The code of one line by its 0-based index.
    pub(super) fn at(&self, i: usize) -> &str {
        self.spans.get(i).map_or("", |&(a, b)| &self.code[a..b])
    }

    // How many lines the text holds.
    pub(super) fn len(&self) -> usize {
        self.spans.len()
    }

    // Blank one line's code to spaces in place, its byte width kept so later lines stay put.
    pub(super) fn blank(&mut self, i: usize) {
        if let Some(&(a, b)) = self.spans.get(i) {
            self.code.replace_range(a..b, &" ".repeat(b - a));
        }
    }
}

// One text being blanked: a `&str` cursor over the source, and one running buffer of its code.
pub(super) struct Blank<'a> {
    text: &'a str,
    at: usize,
    line: String,
    code: String,
    spans: Vec<(usize, usize)>,
    ended: bool,
}

impl<'a> Blank<'a> {
    // The last character kept as code on this line: a quote right after one is a digit's separator, not a literal.
    pub(super) fn last(&self) -> Option<char> {
        self.line.chars().last()
    }

    // The character `k` ahead; a language that looks past the current one reads it here.
    pub(super) fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    // Step over `n` characters without keeping them.
    pub(super) fn skip(&mut self, n: usize) {
        for _ in 0..n {
            match self.text[self.at..].chars().next() {
                Some(c) => self.at += c.len_utf8(),
                None => break,
            }
        }
    }

    // Keep one character as code.
    pub(super) fn hold(&mut self, c: char) {
        self.line.push(c);
        self.at += c.len_utf8();
    }

    // The blank left where a comment or a literal stood.
    pub(super) fn gap(&mut self) {
        if !self.line.ends_with(' ') {
            self.line.push(' ');
        }
    }

    // End the current line in the buffer and step over its newline.
    pub(super) fn eol(&mut self) {
        let start = self.code.len();
        self.code.push_str(&std::mem::take(&mut self.line));
        self.spans.push((start, self.code.len()));
        self.at += 1;
    }

    // Step to the end of this line, stopping on its newline.
    pub(super) fn skip_to_eol(&mut self) {
        while let Some(c) = self.text[self.at..].chars().next() {
            if c == '\n' {
                break;
            }
            self.at += c.len_utf8();
        }
    }

    // Step past a block comment's body; CP has no nested block comments.
    pub(super) fn skip_block(&mut self) {
        while self.at < self.text.len() {
            match (self.peek(0), self.peek(1)) {
                (Some('\n'), _) => self.eol(),
                (Some('*'), Some('/')) => {
                    self.skip(2);
                    return;
                }
                _ => self.skip(1),
            }
        }
    }

    // Step past a quoted body: an escape holds the next character, an unescaped `close` ends it.
    pub(super) fn skip_quote(&mut self, close: char) {
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => self.eol(),
                Some('\\') => {
                    self.skip(1);
                    if self.peek(0) == Some('\n') {
                        self.eol();
                    } else {
                        self.skip(1);
                    }
                }
                Some(c) if c == close => {
                    self.skip(1);
                    return;
                }
                _ => self.skip(1),
            }
        }
    }

    // Step past a raw string's body, which ends only where `close` says.
    fn skip_run(&mut self, close: &[char]) {
        let width = close.len();
        while self.peek(0).is_some() {
            if self.peek(0) == Some('\n') {
                self.eol();
                continue;
            }
            if (0..width).all(|k| self.peek(k) == Some(close[k])) {
                self.skip(width);
                return;
            }
            self.skip(1);
        }
    }

    // Flush the last line a text without a closing newline leaves in the buffer, and hand back its code view.
    fn finish(mut self) -> Code {
        if !self.ended && !self.text.is_empty() {
            let start = self.code.len();
            self.code.push_str(&std::mem::take(&mut self.line));
            self.spans.push((start, self.code.len()));
        }
        Code {
            code: self.code,
            spans: self.spans,
        }
    }
}

// Blank one text; `token` consumes whatever CP calls a comment or a literal.
pub(super) fn strip(text: &str, token: fn(&mut Blank, char) -> bool) -> Code {
    let mut blank = Blank {
        text,
        at: 0,
        line: String::new(),
        code: String::with_capacity(text.len()),
        spans: Vec::new(),
        ended: text.ends_with('\n'),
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

// A raw string's body: `R"mark(…)mark"`. The opening quote stands `quote_at` characters ahead of the cursor.
pub(super) fn raw(blank: &mut Blank, quote_at: usize) {
    blank.skip(quote_at + 1);
    let mut mark = String::new();
    let mut opened = false;
    while let Some(c) = blank.peek(0) {
        if c == '\n' {
            break;
        }
        if c == '(' {
            blank.skip(1);
            opened = true;
            break;
        }
        if c == '"' || c == ')' || mark.chars().count() >= 16 {
            break;
        }
        mark.push(c);
        blank.skip(1);
    }
    blank.gap();
    if !opened {
        return;
    }
    let mut close: Vec<char> = vec![')'];
    close.extend(mark.chars());
    close.push('"');
    blank.skip_run(&close);
}

// Every `open`-`close` pair, in the order the openers come.
pub(super) fn frames(code: &Code, open: char, close: char) -> Vec<(usize, usize)> {
    let mut stack: Vec<usize> = Vec::new();
    let mut out = Vec::new();
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate() {
        for ch in line.chars() {
            if ch == open {
                stack.push(at);
            } else if ch == close
                && let Some(opened) = stack.pop()
            {
                out.push((opened, at));
            }
        }
    }
    out
}

// Each opening line's closing line; a line that opens twice keeps the wider pair.
pub(super) fn ends(code: &Code, open: char, close: char) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; code.len()];
    for (opened, closed) in frames(code, open, close) {
        if let Some(slot) = out.get_mut(opened) {
            *slot = Some(slot.map_or(closed, |held| held.max(closed)));
        }
    }
    out
}

// The suffixes this sorter answers to; a header belongs to no half in particular, which is why there is one language and not two.
pub(crate) const SUFFIXES: &[&str] = &[
    "c", "h", "cc", "hh", "cpp", "hpp", "cxx", "hxx", "inl", "ipp",
];

// The suffixes a compiler compiles on its own; every other suffix this language claims is a header.
const UNITS: &[&str] = &["c", "cc", "cpp", "cxx"];

// Whether a file is a translation unit rather than a header.
pub(super) fn source(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| UNITS.contains(&ext))
}

// Words that open a piece of their own and name what it is.
const HEADS: &[&str] = &[
    "namespace",
    "class",
    "struct",
    "union",
    "enum",
    "using",
    "typedef",
];

// Words that open a block without naming a piece, so a line that leads with one is no declaration.
const CONTROL: &[&str] = &[
    "if",
    "else",
    "for",
    "while",
    "do",
    "switch",
    "catch",
    "try",
    "return",
    "case",
    "default",
    "goto",
    "throw",
    "new",
    "delete",
    "break",
    "continue",
    "sizeof",
    "static_assert",
];

// Words that may stand before a declaration's own head.
const MODIFIERS: &[&str] = &[
    "inline",
    "static",
    "explicit",
    "virtual",
    "constexpr",
    "consteval",
    "constinit",
    "friend",
    "const",
    "volatile",
    "mutable",
    "register",
    "thread_local",
];

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let mut code = strip(text, token);
    directives(&raw, &mut code);
    let ends = ends(&code, '{', '}');
    let mut table = Table::new(raw.len(), &LANGUAGE);
    pieces(&raw, &code, &ends, &mut table);
    hats(&raw, &mut table);
    control(&code, &ends, &mut table);
    table
}

// What a piece of this file is: `namespace`, `class`, `enum`, `function`, `using`, `typedef`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

// Blank every preprocessor line out of the code: a directive's braces are not a body, and a macro body may hold any of them.
fn directives(raw: &[&str], code: &mut Code) {
    let mut at = 0;
    while at < raw.len() {
        if !raw[at].trim_start().starts_with('#') {
            at += 1;
            continue;
        }
        loop {
            code.blank(at);
            let continues = raw[at].trim_end().ends_with('\\');
            at += 1;
            if !continues || at >= raw.len() {
                break;
            }
        }
    }
}

// Every declaration: the line it opens on, the line it ends on, and what it declares. A function's body declares no further function, so only the types it holds are read there: a call inside one is no piece, however it ends.
fn pieces(raw: &[&str], code: &Code, ends: &[Option<usize>], table: &mut Table) {
    let mut at = 0;
    while at < code.len() {
        if code.at(at).trim_start().is_empty() {
            at += 1;
            continue;
        }
        let Some((open, body)) = span(code, at) else {
            at += 1;
            continue;
        };
        let header = header_text(raw, code, at, open);

        let Some(label) = classify(&header) else {
            at += 1;
            continue;
        };
        let close = if body {
            ends.get(open).copied().flatten().unwrap_or(open)
        } else {
            open
        };
        table.span(
            at,
            close,
            Some(label.to_string()),
            Some(without_body(&header)),
        );
        // A function's body hands out no further function: its own blocks belong to `control`. The line that closes it is read again when it still holds the next declaration, as `} int h(void) {` does.
        at = if body && label == "function" && close > at && rest(code, close) {
            close
        } else if body && label == "function" && close > at {
            close + 1
        } else {
            at + 1
        };
    }
    holds(code, ends, table);
}

// The types a function's body declares: C allows them where C++ allows only a statement, and a type is a piece wherever it stands. The body's own lines are read once, after every outer declaration is placed.
fn holds(code: &Code, ends: &[Option<usize>], table: &mut Table) {
    for at in 0..code.len() {
        if code.at(at).trim_start().is_empty() {
            continue;
        }
        let Some((open, body)) = span(code, at) else {
            continue;
        };
        let word = lead_word(code.at(at));

        if word != "struct" && word != "union" && word != "enum" && word != "typedef" {
            continue;
        }
        // Only a type standing inside a body is read here: one at a file's own level is already placed.
        if table.key(at) {
            continue;
        }
        let close = if body {
            ends.get(open).copied().flatten().unwrap_or(open)
        } else {
            open
        };
        table.span(at, close, Some(word), Some(joined(code, at, close)));
    }
}

// Whether a line holds anything besides the braces and semicolons of what closed above it.
fn rest(code: &Code, at: usize) -> bool {
    !code
        .at(at)
        .trim_start()
        .trim_start_matches(['}', ';'])
        .trim()
        .is_empty()
}

// A piece's own lines as one line, so a signature never carries the whitespace of how it was wrapped.
fn joined(code: &Code, head: usize, close: usize) -> String {
    let (lines, _) = code.lines();
    lines
        .take(close + 1)
        .skip(head)
        .flat_map(|line| line.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

// Comments: a run's first
fn hats(raw: &[&str], table: &mut Table) {
    let mut at = 0;
    while at < raw.len() {
        let line = raw[at].trim_start();

        if !line.starts_with("//") && !line.starts_with("/*") {
            at += 1;
            continue;
        }
        let end = if line.starts_with("/*") && !line.contains("*/") {
            (at + 1..raw.len())
                .find(|probe| raw[*probe].contains("*/"))
                .unwrap_or(at)
        } else {
            let mut end = at;
            while end + 1 < raw.len() && raw[end + 1].trim_start().starts_with("//") {
                end += 1;
            }
            end
        };
        table.span(at, end, None, None);
        at = end + 1;
    }
}

// A long function's own control-flow blocks: the blocks a reader jumps between inside one body.
fn control(code: &Code, ends: &[Option<usize>], table: &mut Table) {
    for (open, close) in frames(code, '{', '}') {
        if close <= open + LONG || !table.line(open).is_some_and(Line::head) {
            continue;
        }
        if table.line(open).and_then(shape) != Some("function") {
            continue;
        }
        let (lines, _) = code.lines();
        for (at, line) in lines.enumerate().take(close).skip(open + 1) {
            if table.key(at) || !block_head(line.trim()) {
                continue;
            }
            let end = ends.get(at).copied().flatten().unwrap_or(at);
            table.span(at, end, None, None);
        }
    }
}

// The head word of a header once its modifiers and any leading closing braces are behind it.
fn lead_word(header: &str) -> String {
    let line = header
        .trim_start()
        .trim_start_matches(['}', ';'])
        .trim_start();
    for token in line.split_whitespace() {
        let word = raw_word(token);
        if word.is_empty() {
            continue;
        }
        if MODIFIERS.contains(&word.as_str()) {
            continue;
        }
        return word;
    }
    String::new()
}

// What a declaration is, from its header alone: its own head word when it names one, `function` when it opens a callable, nothing for a statement.
fn classify(header: &str) -> Option<&'static str> {
    let line = header
        .trim_start()
        .trim_start_matches(['}', ';'])
        .trim_start();
    let word = lead_word(line);
    if let Some(head) = HEADS.iter().find(|head| **head == word.as_str()) {
        return Some(head);
    }
    // `extern "C" {` wraps declarations without declaring one.
    if word == "extern" && line.contains("\"C\"") {
        return Some("extern");
    }
    if CONTROL.contains(&word.as_str()) {
        return None;
    }
    function(line)
}

// Whether a header opens a callable: a body after its parameters, or a prototype that ends them.
fn function(line: &str) -> Option<&'static str> {
    let paren = line.find('(')?;
    let before = &line[..paren];
    if line.contains("operator") {
        return Some("function");
    }
    // A call on the way to somewhere else is a statement, not a declaration.
    if [
        "=", "<<", ">>", "+=", "-=", "*=", "/=", "++", "--", "==", "!=",
    ]
    .iter()
    .any(|mark| before.contains(mark))
    {
        return None;
    }
    let opens = line.trim_end().ends_with('{');
    let declares = line.trim_end().ends_with(';') && !before.trim().is_empty();
    (opens || declares).then_some("function")
}

// A header's ends: the line its body opens on, and whether it has a body at all. Parentheses and brackets are counted, so a wrapped parameter list stays inside the header.
fn span(code: &Code, start: usize) -> Option<(usize, bool)> {
    let mut paren = 0i64;
    let mut square = 0i64;
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate().skip(start) {
        for c in line.chars() {
            match c {
                '(' => paren += 1,
                ')' => paren -= 1,
                '[' => square += 1,
                ']' => square -= 1,
                '{' if paren <= 0 && square <= 0 => return Some((at, true)),
                ';' if paren <= 0 && square <= 0 => return Some((at, false)),
                _ => {}
            }
        }
    }
    None
}

// A header's lines joined into one, so a wrapped signature reads as one line. The line the body opens on is cut at its brace, so a one-line body never joins the signature. A preprocessor line joins nothing: a macro is no part of the signature it stands above.
fn header_text(raw: &[&str], code: &Code, head: usize, open: usize) -> String {
    let mut text = String::new();
    for (at, line) in raw.iter().enumerate().take(open).skip(head) {
        if code.at(at).trim().is_empty() {
            continue;
        }
        let line = line.trim();

        if line.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line);
    }
    let last = raw.get(open).map_or("", |line| line.trim());
    let last = match last.find('{') {
        Some(at) => last[..=at].trim_end_matches(|c: char| c != '{'),
        None => last,
    };
    if !last.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(last);
    }
    text
}

// A header with its body's own punctuation behind it: `int f() {` → `int f()`, `class Foo : public Bar {` → `class Foo : public Bar`. A declaration sharing the previous body's closing line keeps that brace out of its own name: `} int h(void)` → `int h(void)`.
fn without_body(header: &str) -> String {
    let mut exact = header.trim().trim_start_matches(['}', ';']).trim_start();
    for tail in ["{", ";"] {
        if let Some(rest) = exact.strip_suffix(tail) {
            exact = rest.trim_end();
        }
    }
    exact.to_string()
}

// A line that opens a block inside a long function: a keyword, or a brace that ends the line behind an expression.
fn block_head(line: &str) -> bool {
    let line = line.trim_start_matches('}').trim_start();
    for word in ["if", "else", "for", "while", "switch", "do", "try", "catch"] {
        if let Some(rest) = line.strip_prefix(word)
            && (rest.is_empty() || rest.starts_with([' ', '(']))
        {
            return true;
        }
    }
    line.ends_with('{')
}

// A token's leading identifier: `std::vector<int>` → `std`, `~Foo()` → the empty word.
fn raw_word(token: &str) -> String {
    token
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

// The CP delimiters: comments, quoted and char literals, and the raw strings C++ adds.
fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '/' if blank.peek(1) == Some('/') => {
            blank.skip(2);
            blank.skip_to_eol();
            blank.gap();
        }
        '/' if blank.peek(1) == Some('*') => {
            blank.skip(2);
            blank.skip_block();
            blank.gap();
        }
        '"' => {
            blank.skip(1);
            blank.gap();
            blank.skip_quote('"');
        }
        '\'' => return quote(blank),
        'R' if blank.peek(1) == Some('"') => raw(blank, 1),
        'L' | 'u' | 'U' => return prefixed(blank, c),
        _ => return false,
    }
    true
}

// A char literal closes within a few characters; a digit's own separator never opens one.
fn quote(blank: &mut Blank) -> bool {
    if blank
        .last()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        blank.hold('\'');
        return true;
    }
    if blank.peek(1) == Some('\\') {
        for k in 2..14 {
            match blank.peek(k) {
                Some('\'') => {
                    blank.skip(k + 1);
                    blank.gap();
                    return true;
                }
                Some('\n') | None => break,
                _ => {}
            }
        }
    } else if blank.peek(2) == Some('\'') {
        blank.skip(3);
        blank.gap();
        return true;
    }
    blank.hold('\'');
    true
}

// `L"…"`, `u8"…"`, `U"…"`, and the raw strings behind the same prefixes: `LR"(…)"`, `u8R"(…)"`.
fn prefixed(blank: &mut Blank, c: char) -> bool {
    let mut k = 1;
    if c == 'u' && blank.peek(1) == Some('8') {
        k = 2;
    }
    if blank.peek(k) == Some('R') && blank.peek(k + 1) == Some('"') {
        raw(blank, k + 1);
        return true;
    }
    match blank.peek(k) {
        Some('"') => {
            blank.skip(k + 1);
            blank.gap();
            blank.skip_quote('"');
            true
        }
        Some('\'') => {
            blank.skip(k);
            quote(blank)
        }
        _ => {
            blank.hold(c);
            true
        }
    }
}
