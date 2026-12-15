// The Go scan: a cursor and a line buffer, driven by Go's own delimiters.
// The Go sorter: which lines are key, what each piece is, and where its block ends.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The code view of one text: comments and literals blanked, code kept, its lines as slices of one buffer.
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

    // One line by 0-based index.
    fn line(&self, at: usize) -> &str {
        self.spans
            .get(at)
            .map_or("", |&(a, b)| &self.code[a..b])
    }

    // How many lines the text holds.
    fn len(&self) -> usize {
        self.spans.len()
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
    // The character `k` ahead; a token that looks past the current one reads it here.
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

    // Step past a block comment's body; Go's comments do not nest.
    pub(crate) fn skip_block(&mut self) {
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

    // Step past an interpreted string or a rune: a backslash holds the next character, and a literal left open at its line ends there.
    fn skip_quote(&mut self, close: char) {
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => return,
                Some('\\') => {
                    if self.peek(1) == Some('\n') {
                        self.skip(1);
                        return;
                    }
                    self.skip(2);
                }
                Some(c) if c == close => {
                    self.skip(1);
                    return;
                }
                _ => self.skip(1),
            }
        }
    }

    // Step past a raw string: no escape reaches inside it, and it runs over any number of lines.
    pub(crate) fn skip_raw(&mut self) {
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => self.eol(),
                Some('`') => {
                    self.skip(1);
                    return;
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

// Blank one text; `token` consumes whatever Go calls a comment or a literal.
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

// Every `open`-`close` pair, in the order the openers come.
fn frames(code: &Code, open: char, close: char) -> Vec<(usize, usize)> {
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
fn ends(code: &Code, open: char, close: char) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; code.len()];
    for (opened, closed) in frames(code, open, close) {
        if let Some(slot) = out.get_mut(opened) {
            *slot = Some(slot.map_or(closed, |held| held.max(closed)));
        }
    }
    out
}

// The suffix this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["go"];

// Words that open a piece: a declaration, its grouping, or the file's own clause. Go prefixes them with nothing.
const HEADS: &[&str] = &["package", "import", "func", "type", "var", "const"];

// Heads whose declaration may stand as a parenthesised group over several lines.
const GROUPED: &[&str] = &["import", "type", "var", "const"];

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let code = strip(text, token);
    let braces = ends(&code, '{', '}');
    let parens = frames(&code, '(', ')');
    let mut table = Table::new(raw.len(), &LANGUAGE);
    let funcs = pieces(&raw, &code, &braces, &parens, &mut table);
    hats(&raw, &mut table);
    control(&code, &braces, &funcs, &mut table);
    table
}

// Every top-level declaration: the line it opens on, the line it ends on, and what it binds.
fn pieces(
    raw: &[&str],
    code: &Code,
    braces: &[Option<usize>],
    parens: &[(usize, usize)],
    table: &mut Table,
) -> Vec<(usize, usize, usize)> {
    let mut funcs = Vec::new();
    let mut skip_until: Option<usize> = None;
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate() {
        if skip_until.is_some_and(|end| at <= end) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(kind) = head_of(trimmed) else {
            continue;
        };
        // A group is closed by its own paren, not by a brace; a body is closed by the brace Go's own semicolon rule puts on the header's last line.
        let grouped = GROUPED.contains(&kind) && rest_of(trimmed, kind).starts_with('(');
        let (open, close) = if grouped {
            match parens.iter().find(|(open, _)| *open == at) {
                Some((_, close)) => (at, *close),
                None => (at, at),
            }
        } else {
            match span(code, at) {
                Some((open, true)) => (open, braces.get(open).copied().flatten().unwrap_or(open)),
                Some((open, false)) => (open, open),
                None => continue,
            }
        };
        skip_until = Some(close);
        let exact = body_text(raw, at, open, kind);
        let head = Some(kind.to_string());
        if !grouped {
            table.span(at, close, head, Some(exact));
            if kind == "func" && close > open {
                funcs.push((at, open, close));
            }
            continue;
        }
        // A group binds no name on its own line: the rows inside it do, and the group is only the frame around them. A row that opens a body of its own keys that body's lines itself, so its interior is left alone. An import group stays one piece: what it names is a path, not a declaration.
        table.span(at, close, head, Some(exact));
        if kind == "import" {
            continue;
        }
        let mut body = at;
        for (row, text) in raw.iter().enumerate().take(close).skip(at + 1) {
            if row <= body {
                continue;
            }
            let code_line = code.line(row).trim();
            if code_line.is_empty() {
                continue;
            }
            if parens
                .iter()
                .any(|(opens, closes)| *opens == row && *closes > row)
            {
                continue;
            }
            match row_head(strip_line_comment(text.trim())) {
                Some(named) => {
                    // A row that opens a body reaches to that body's own close, the way a top-level declaration does: `Group struct {` covers its fields.
                    let end = match braces.get(row).copied().flatten() {
                        Some(end) if end > row => end,
                        _ => row,
                    };
                    table.reach(row, end, Some(kind.to_string()), Some(named));
                    body = end;
                }
                None => table.reach(row, row, None, None),
            }
        }
    }
    funcs
}

// Comment blocks: their first and last lines are key, whatever they hold.
fn hats(raw: &[&str], table: &mut Table) {
    let n = raw.len();
    let mut at = 0;
    while at < n {
        if !is_hat(raw[at].trim_start()) {
            at += 1;
            continue;
        }
        let start = at;
        let mut end = at;
        let mut block = raw[at].trim_start().starts_with("/*") && !raw[at].contains("*/");
        let mut probe = at + 1;
        while probe < n {
            let line = raw[probe].trim_start();
            if block {
                end = probe;
                if line.contains("*/") {
                    block = false;
                }
                probe += 1;
                continue;
            }
            if !is_hat(line) {
                break;
            }
            end = probe;
            block = line.starts_with("/*") && !line.contains("*/");
            probe += 1;
        }
        // A hat that owns nothing is prose, and prose gets no number — except at the file's own head, which a change can name.
        if start == 0 || (end + 1 < n && !raw[end + 1].trim().is_empty()) {
            table.span(start, end, None, None);
        }
        at = end + 1;
    }
}

// A long function's own control-flow blocks: the branches, loops and switches of its body.
fn control(
    code: &Code,
    braces: &[Option<usize>],
    funcs: &[(usize, usize, usize)],
    table: &mut Table,
) {
    for &(head, open, close) in funcs {
        if close <= head + LONG {
            continue;
        }
        let (lines, _) = code.lines();
        for (at, line) in lines.enumerate().take(close).skip(open + 1) {
            if table.key(at) || !control_head(line.trim()) {
                continue;
            }
            let end = braces.get(at).copied().flatten().unwrap_or(at);
            table.span(at, end, None, None);
        }
    }
}

// The head word of a declaration; `None` when the line opens no piece.
fn head_of(line: &str) -> Option<&'static str> {
    let word = line
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>();
    HEADS.iter().copied().find(|head| *head == word)
}

// What stands after the head word on its own line.
fn rest_of<'a>(line: &'a str, kind: &str) -> &'a str {
    line.strip_prefix(kind).unwrap_or(line).trim_start()
}

// A header's ends: the line the body opens on, and whether there is a body at all. Go puts the brace on the line that closes the signature, so the first brace outside a paren or a bracket is the body's.
fn span(code: &Code, start: usize) -> Option<(usize, bool)> {
    let mut paren = 0i64;
    let mut square = 0i64;
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate().skip(start) {
        for ch in line.chars() {
            match ch {
                '(' => paren += 1,
                ')' => paren -= 1,
                '[' => square += 1,
                ']' => square -= 1,
                '{' if paren <= 0 && square <= 0 => return Some((at, true)),
                _ => {}
            }
        }
        if paren <= 0 && square <= 0 {
            return Some((at, false));
        }
    }
    None
}

// A declaration's own header, with the body's opener behind it: `func Foo() int {` → `func Foo() int`.
fn body_text(raw: &[&str], head: usize, open: usize, kind: &str) -> String {
    let mut text = String::new();
    for line in raw.iter().take(open + 1).skip(head) {
        let line = strip_line_comment(line).trim();
        if line.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line);
    }
    let text = text.trim();
    if GROUPED.contains(&kind) && rest_of(text, kind).starts_with('(') {
        return text.trim_end_matches('(').trim_end_matches(' ').to_string();
    }
    for tail in ["{}", "{"] {
        if let Some(rest) = text.strip_suffix(tail) {
            return rest.trim_end().to_string();
        }
    }
    text.to_string()
}

// Strip a trailing `//` comment outside string or rune literals.
fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && q != b'`' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if matches!(b, b'"' | b'\'' | b'`') {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            return &line[..i];
        }
        i += 1;
    }
    line
}

// The kind of piece a line opens: the head word of its label.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| HEADS.contains(word))
}

// One row inside a parenthesised group, as what it binds: `MaxSize = 10` keeps its own text, and `Group struct {` loses the brace its body opens with.
fn row_head(text: &str) -> Option<String> {
    let name: String = text
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        return None;
    }
    Some(text.trim_end_matches('{').trim_end().to_string())
}

fn is_hat(line: &str) -> bool {
    line.starts_with("//") || line.starts_with("/*")
}

// A line that opens a block inside a long function, or the second half of `} else {`.
fn control_head(line: &str) -> bool {
    let head = line.strip_prefix('}').map_or(line, str::trim_start);
    for word in ["if", "for", "switch", "select", "else"] {
        if let Some(rest) = head.strip_prefix(word)
            && (rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with('{'))
        {
            return true;
        }
    }
    // A closure the line opens: `go func() {` and `defer func() {`.
    line.ends_with('{') && line.contains("func(")
}

// Go's delimiters: a line comment, a block comment, an interpreted literal, a raw literal and a rune.
pub(super) fn token(blank: &mut Blank, c: char) -> bool {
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
        '`' => {
            blank.skip(1);
            blank.gap();
            blank.skip_raw();
        }
        '\'' => {
            blank.skip(1);
            blank.gap();
            blank.skip_quote('\'');
        }
        _ => return false,
    }
    true
}
