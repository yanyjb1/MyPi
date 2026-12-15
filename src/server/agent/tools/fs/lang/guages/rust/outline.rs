// The Rust sorter: which lines are key, what each piece is, and where it ends.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The code view of one text: comments and literals blanked to spaces, code kept, its lines as slices of the source.
pub(crate) struct Code {
    code: String,
    spans: Vec<(usize, usize)>,
}

impl Code {
    // Every line in order, and how many there are.
    pub(crate) fn lines(&self) -> (impl Iterator<Item = &str>, usize) {
        (
            self.spans.iter().map(|&(a, b)| &self.code[a..b]),
            self.spans.len(),
        )
    }

    // The code of one line by its 0-based index.
    pub(crate) fn at(&self, i: usize) -> &str {
        self.spans.get(i).map_or("", |&(a, b)| &self.code[a..b])
    }

    // How many lines the text holds.
    pub(crate) fn len(&self) -> usize {
        self.spans.len()
    }
}

// One text being blanked: a `&str` cursor over the source, and one running buffer of its code.
pub(crate) struct Blank<'a> {
    text: &'a str,
    at: usize,
    line: String,
    code: String,
    spans: Vec<(usize, usize)>,
    ended: bool,
}

impl<'a> Blank<'a> {
    // The character `k` ahead; a language that looks past the current one reads it here.
    pub(crate) fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    // Step over `n` characters without keeping them.
    pub(crate) fn skip(&mut self, n: usize) {
        for _ in 0..n {
            match self.text[self.at..].chars().next() {
                Some(c) => self.at += c.len_utf8(),
                None => break,
            }
        }
    }

    // Keep one character as code.
    pub(crate) fn hold(&mut self, c: char) {
        self.line.push(c);
        self.at += c.len_utf8();
    }

    // The blank left where a comment or a literal stood.
    pub(crate) fn gap(&mut self) {
        if !self.line.ends_with(' ') {
            self.line.push(' ');
        }
    }

    // End the current line in the buffer and step over its newline.
    pub(crate) fn eol(&mut self) {
        let start = self.code.len();
        self.code.push_str(&std::mem::take(&mut self.line));
        self.spans.push((start, self.code.len()));
        self.at += 1;
    }

    // Step to the end of this line, stopping on its newline.
    pub(crate) fn skip_to_eol(&mut self) {
        while let Some(c) = self.text[self.at..].chars().next() {
            if c == '\n' {
                break;
            }
            self.at += c.len_utf8();
        }
    }

    // Step past a block comment's body; `nested` lets the opener begin another one.
    pub(crate) fn skip_block(&mut self, nested: bool) {
        let mut depth = 1;
        while self.at < self.text.len() {
            match (self.peek(0), self.peek(1)) {
                (Some('\n'), _) => self.eol(),
                (Some('/'), Some('*')) if nested => {
                    depth += 1;
                    self.skip(2);
                }
                (Some('*'), Some('/')) => {
                    depth -= 1;
                    self.skip(2);
                    if depth == 0 {
                        return;
                    }
                }
                _ => self.skip(1),
            }
        }
    }

    // Step past a quoted body: an escape holds the next character, an unescaped `close` ends it.
    pub(crate) fn skip_quote(&mut self, close: char) {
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

    // Step past a raw string's body: it ends at a quote followed by `hashes` hashes.
    pub(crate) fn skip_raw(&mut self, hashes: usize) {
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => self.eol(),
                Some('"') => {
                    let mut k = 1;
                    while k <= hashes && self.peek(k) == Some('#') {
                        k += 1;
                    }
                    if k == hashes + 1 {
                        self.skip(k);
                        return;
                    }
                    self.skip(1);
                }
                _ => self.skip(1),
            }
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

// Blank one text; `token` consumes whatever Rust calls a comment or a literal.
pub(crate) fn strip(text: &str, token: fn(&mut Blank, char) -> bool) -> Code {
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

// Every `open`-`close` pair, in the order the openers come.
pub(crate) fn frames(code: &Code, open: char, close: char) -> Vec<(usize, usize)> {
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
pub(crate) fn ends(code: &Code, open: char, close: char) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; code.len()];
    for (opened, closed) in frames(code, open, close) {
        if let Some(slot) = out.get_mut(opened) {
            *slot = Some(slot.map_or(closed, |held| held.max(closed)));
        }
    }
    out
}

// The suffix this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["rs"];

// Words that begin a piece once its modifiers are behind it.
const HEADS: &[&str] = &[
    "fn",
    "struct",
    "enum",
    "union",
    "trait",
    "impl",
    "mod",
    "use",
    "const",
    "static",
    "type",
    "extern",
    "macro_rules!",
    "macro",
];

// Words that may stand before a head, or between two of them (`pub async unsafe fn`).
const MODIFIERS: &[&str] = &[
    "pub", "const", "unsafe", "async", "default", "auto", "gen", "extern",
];

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let code = strip(text, token);
    let ends = ends(&code, '{', '}');
    let mut table = Table::new(raw.len(), &LANGUAGE);
    let fn_bodies = pieces(&raw, &code, &ends, &mut table);
    hats(&raw, &code, &mut table);
    control(&code, &ends, &fn_bodies, &mut table);
    table
}

// Every declaration: the line it opens on, the line it ends on, and what it binds.
fn pieces(
    raw: &[&str],
    code: &Code,
    ends: &[Option<usize>],
    table: &mut Table,
) -> Vec<(usize, usize)> {
    let mut fn_bodies = Vec::new();
    let mut skip_to: Option<usize> = None;
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate() {
        if skip_to.is_some_and(|end| at <= end) {
            continue;
        }
        let Some(kind) = head_of(line.trim_start()) else {
            continue;
        };
        let Some((open, body)) = span(code, at) else {
            continue;
        };
        let header = header_text(raw, at, open);
        let (label, exact) = names_of(kind, &header);
        let close = if body {
            ends.get(open).copied().flatten().unwrap_or(open)
        } else {
            open
        };
        table.span(at, close, Some(label), exact);
        if kind == "fn" && body && close > open + LONG {
            fn_bodies.push((open, close));
        }
        if open > at {
            skip_to = Some(open);
        }
    }
    fn_bodies
}

// Comment and attribute blocks: their first and last lines are key, whatever they hold.
fn hats(raw: &[&str], code: &Code, table: &mut Table) {
    let n = raw.len();
    let mut at = 0;
    while at < n {
        if !is_hat(raw[at].trim_start()) {
            at += 1;
            continue;
        }
        let start = at;
        let mut depth = bracket_delta(code.at(at));
        let mut end = at;
        let mut probe = at + 1;
        while probe < n {
            let line = raw[probe].trim_start();
            if depth > 0 || is_hat(line) {
                depth += bracket_delta(code.at(probe));
                end = probe;
                probe += 1;
                continue;
            }
            break;
        }
        // A hat that owns nothing is prose, and prose gets no number — except at the file's own head, which is always worth a line a change can name.
        if start == 0 || (end + 1 < n && !raw[end + 1].trim().is_empty()) {
            table.span(start, end, None, None);
        }
        at = end + 1;
    }
}

// A long function's own control-flow blocks: `if`, `match`, `loop`, and the closures after a `=`.
fn control(code: &Code, ends: &[Option<usize>], fn_bodies: &[(usize, usize)], table: &mut Table) {
    for &(open, close) in fn_bodies {
        let (lines, _) = code.lines();
        for (at, line) in lines.enumerate().take(close).skip(open + 1) {
            if !control_head(line.trim()) || table.key(at) {
                continue;
            }
            let end = ends.get(at).copied().flatten().unwrap_or(at);
            table.span(at, end, None, None);
        }
    }
}

// The head word of a declaration, once its modifiers are behind it; `None` when the line opens no piece. `pub async fn` → `fn`, `pub(in crate::foo) const fn` → `fn`.
fn head_of(line: &str) -> Option<&'static str> {
    let mut rest = line.trim_start();
    if let Some(after_pub) = rest.strip_prefix("pub")
        && let Some(after_paren) = after_pub.trim_start().strip_prefix('(')
        && let Some(close) = after_paren.find(')')
    {
        rest = after_paren[close + 1..].trim_start();
    }
    let mut fallback: Option<&'static str> = None;
    for raw in rest.split_whitespace() {
        if raw.starts_with('#') || raw.starts_with('!') {
            continue;
        }
        let word: String = raw
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '!')
            .collect();
        if word.is_empty() {
            continue;
        }
        if matches!(word.as_str(), "const" | "extern") {
            fallback = HEADS.iter().copied().find(|head| *head == word);
            continue;
        }
        if let Some(head) = HEADS.iter().copied().find(|head| *head == word) {
            return Some(head);
        }
        if MODIFIERS.contains(&word.as_str()) {
            continue;
        }
        return fallback;
    }
    fallback
}

// A header's ends: the line the body opens on, and whether there is a body at all. Brackets are counted, so a wrapped `where` clause and nested generics stay inside the header; `->` and `=>` contribute no closing angle.
fn span(code: &Code, start: usize) -> Option<(usize, bool)> {
    let mut paren = 0i64;
    let mut square = 0i64;
    let mut angle = 0i64;
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate().skip(start) {
        let mut prev = '\0';
        for c in line.chars() {
            match c {
                '(' => paren += 1,
                ')' => paren -= 1,
                '[' => square += 1,
                ']' => square -= 1,
                '<' => angle += 1,
                '>' => {
                    if !matches!(prev, '-' | '=') {
                        angle -= 1;
                    }
                }
                '{' if paren <= 0 && square <= 0 && angle <= 0 => return Some((at, true)),
                ';' if paren <= 0 && square <= 0 => return Some((at, false)),
                _ => {}
            }
            prev = c;
        }
    }
    None
}

// A header's lines joined into one, so a wrapped signature reads as one line.
fn header_text(raw: &[&str], head: usize, open: usize) -> String {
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
    text
}

// What a declaration is: the head template it reads by, and the line's own header with its body's opener dropped. `pub async fn send` → `pub async fn` and `pub async fn send`; `impl Display for Env` → `impl a for b` and `impl Display for Env`.
fn names_of(kind: &'static str, header: &str) -> (String, Option<String>) {
    let exact = without_body(header, kind);
    let mut label = words_before(&exact, kind);
    if !label.is_empty() {
        label.push(' ');
    }
    label.push_str(kind);
    if kind == "impl" && exact.contains(" for ") {
        label.push_str(" a for b");
    }
    (label, Some(exact))
}

// A header with its body's own punctuation behind it: `fn f() {}` → `fn f()`, `struct S;` → `struct S`, while a `use` tree keeps its braces.
fn without_body(header: &str, kind: &str) -> String {
    let mut exact = header.trim();
    if let Some(rest) = exact.strip_suffix(';') {
        exact = rest.trim_end();
    }
    // A `use` tree's braces are its own shape, not a body this piece opens.
    if kind == "use" {
        return exact.to_string();
    }
    if let Some(rest) = exact.strip_suffix("{}") {
        exact = rest.trim_end();
    } else if let Some(rest) = exact.strip_suffix('{') {
        exact = rest.trim_end();
    }
    exact.to_string()
}

// The modifier words standing before the head word, joined: `pub async unsafe fn` → `pub async unsafe`.
fn words_before(header: &str, kind: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for word in header.split_whitespace() {
        if raw_word(word) == kind {
            break;
        }
        out.push(word);
    }
    out.join(" ")
}

// A token's leading identifier: `pub(crate)` → `pub`, `impl<T>` → `impl`.
fn raw_word(token: &str) -> String {
    token
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '!')
        .collect()
}

// The kind of piece a line opens: the head word of its label, so `impl a for b` reads `impl`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| HEADS.contains(word))
}

fn is_hat(line: &str) -> bool {
    // Every comment counts, not only `///` and `//!`: a file's own head is a block like any other.
    line.starts_with("//") || line.starts_with("#[") || line.starts_with("#![")
}

fn bracket_delta(code: &str) -> i32 {
    let mut delta = 0;
    for ch in code.chars() {
        match ch {
            '[' => delta += 1,
            ']' => delta -= 1,
            _ => {}
        }
    }
    delta
}

// A line that opens a multi-line block inside a long function, in three passes: a keyword, the same keyword behind an expression prefix, then a macro call or a closure.
fn control_head(line: &str) -> bool {
    let line = line.trim();
    // A line may close the block above and open the next one: `} else if cond {`.
    let head = line.strip_prefix('}').map_or(line, str::trim_start);
    if control_word(head) {
        return true;
    }
    if control_word(expression_tail(head)) {
        return true;
    }
    // A macro or a closure counts only when its `{` ends the line: `.map(|x| x + 1)` is one line, and a folded `|` is not a block.
    line.ends_with('{') && (line.contains("!{") || line.contains("! {") || closure(line))
}

// The words that open a block, whole: `elsewhere()` and `loop_count` are not two of them.
fn control_word(line: &str) -> bool {
    if line.starts_with("if ") || line.starts_with("match ") || line.starts_with("while ") {
        return true;
    }
    if line.starts_with("for ") {
        return true;
    }
    for word in ["else", "loop", "unsafe", "async"] {
        if let Some(rest) = line.strip_prefix(word)
            && (rest.is_empty() || rest.starts_with(' ') || rest.starts_with('{'))
        {
            return true;
        }
    }
    false
}

// The expression a block may open behind: after `let x =`, after an assignment, after a jump.
fn expression_tail(line: &str) -> &str {
    // `let Some(x) = foo() else {` opens its block at the `else`, not at the call.
    if line.starts_with("let ") && line.trim_end().ends_with("else {") {
        return "else {";
    }
    if let Some(rest) = line.strip_prefix("return ") {
        return rest.trim_start();
    }
    if let Some(rest) = line.strip_prefix("break ") {
        return rest.trim_start();
    }
    match assignment(line) {
        Some(right) => right.trim_start(),
        None => "",
    }
}

// The right side of an assignment, and only an assignment: a comparison is not one.
fn assignment(line: &str) -> Option<&str> {
    let (left, right) = line.split_once('=')?;
    let left = left.trim_end();
    if right.starts_with('=') || left.ends_with(['=', '!', '<', '>']) {
        return None;
    }
    Some(right)
}

// `spawn(move || {` and `.map(|x| {`: the line opens with a closure's brace.
fn closure(line: &str) -> bool {
    line.strip_suffix('{')
        .map(str::trim_end)
        .is_some_and(|head| head.ends_with('|'))
}

// The Rust delimiters: comments, quoted and raw literals, char literals and their prefixes.
pub(super) fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '/' if blank.peek(1) == Some('/') => {
            blank.skip(2);
            blank.skip_to_eol();
            blank.gap();
        }
        '/' if blank.peek(1) == Some('*') => {
            blank.skip(2);
            blank.skip_block(true);
            blank.gap();
        }
        '"' => {
            blank.skip(1);
            blank.gap();
            blank.skip_quote('"');
        }
        '\'' => return quote(blank),
        'r' | 'b' | 'c' => return prefixed(blank, c),
        _ => return false,
    }
    true
}

// A char literal closes within a few characters; a lifetime never closes.
fn quote(blank: &mut Blank) -> bool {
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

// `r"…"`, `r#"…"#`, `b"…"`, `b'…'`, `br#"…"#`, `c"…"`, `cr#"…"#`: the prefixes that keep a literal whole.
fn prefixed(blank: &mut Blank, c: char) -> bool {
    if c == 'r' {
        let mut k = 1;
        while blank.peek(k) == Some('#') {
            k += 1;
        }
        if blank.peek(k) == Some('"') {
            let hashes = k - 1;
            blank.skip(k + 1);
            blank.gap();
            blank.skip_raw(hashes);
            return true;
        }
    }
    if c == 'b' || c == 'c' {
        match blank.peek(1) {
            Some('"') => {
                blank.skip(2);
                blank.gap();
                blank.skip_quote('"');
                return true;
            }
            Some('\'') if c == 'b' => {
                blank.skip(1);
                return quote(blank);
            }
            Some('r') => {
                let mut k = 2;
                while blank.peek(k) == Some('#') {
                    k += 1;
                }
                if blank.peek(k) == Some('"') {
                    let hashes = k - 2;
                    blank.skip(k + 1);
                    blank.gap();
                    blank.skip_raw(hashes);
                    return true;
                }
            }
            _ => {}
        }
    }
    blank.hold(c);
    true
}
