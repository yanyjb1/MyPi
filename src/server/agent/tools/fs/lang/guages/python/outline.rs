// The Python scan: comments and strings blanked out, brackets tracked so a folded line is known.
// The Python sorter: which lines are key, what each piece is, and where its block ends.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The code view of one text: comments and strings blanked to spaces, code kept, its lines as slices of one buffer.
pub(crate) struct Code {
    code: String,
    spans: Vec<(usize, usize)>,
    // True for a line that opened inside a bracket or a triple-quoted string of a line above it.
    carried: Vec<bool>,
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

    // Whether the line at `i` began inside a bracket or a triple-quoted string opened above it.
    pub(crate) fn carried(&self, i: usize) -> bool {
        self.carried.get(i).copied().unwrap_or(false)
    }
}

// One text being blanked: a `&str` cursor over the source, and one running buffer of its code.
struct Blank<'a> {
    text: &'a str,
    at: usize,
    line: String,
    // This line began inside a bracket or a triple-quoted string opened above it.
    open: bool,
    depth: i64,
    // Inside a triple-quoted string this very moment.
    triple: bool,
    code: String,
    spans: Vec<(usize, usize)>,
    carried: Vec<bool>,
    ended: bool,
}

impl<'a> Blank<'a> {
    // The character `k` ahead; a token that looks past the current one reads it here.
    fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    // Step over `n` characters without keeping them.
    fn skip(&mut self, n: usize) {
        for _ in 0..n {
            match self.text[self.at..].chars().next() {
                Some(c) => self.at += c.len_utf8(),
                None => break,
            }
        }
    }

    // Keep one character as code.
    fn hold(&mut self, c: char) {
        self.line.push(c);
        self.at += c.len_utf8();
    }

    // The blank left where a comment or a string stood.
    fn gap(&mut self) {
        if !self.line.ends_with(' ') {
            self.line.push(' ');
        }
    }

    // End the current line in the buffer and step over its newline; the next line knows what still holds it open.
    fn eol(&mut self) {
        let start = self.code.len();
        self.code.push_str(&std::mem::take(&mut self.line));
        self.spans.push((start, self.code.len()));
        self.carried.push(self.open);
        self.at += 1;
        self.open = self.depth > 0 || self.triple;
    }

    // Step to the end of this line, stopping on its newline.
    fn skip_to_eol(&mut self) {
        while let Some(c) = self.text[self.at..].chars().next() {
            if c == '\n' {
                break;
            }
            self.at += c.len_utf8();
        }
    }

    // Step past a one-line string: an escaped character holds nothing, an unclosed quote ends at the line.
    fn skip_quote(&mut self, close: char) {
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => return,
                Some('\\') => {
                    if self.peek(1) == Some('\n') {
                        self.skip(1);
                        self.eol();
                    } else {
                        self.skip(2);
                    }
                }
                Some(c) if c == close => {
                    self.at += 1;
                    return;
                }
                Some(c) => self.at += c.len_utf8(),
                None => return,
            }
        }
    }

    // Step past a triple-quoted body; it may run over any number of lines.
    fn skip_triple(&mut self, quote: char) {
        self.triple = true;
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => self.eol(),
                Some('\\') => {
                    if self.peek(1) == Some('\n') {
                        self.skip(1);
                        self.eol();
                    } else {
                        self.skip(2);
                    }
                }
                Some(c)
                    if c == quote && self.peek(1) == Some(quote) && self.peek(2) == Some(quote) =>
                {
                    self.at += 3;
                    self.triple = false;
                    self.gap();
                    return;
                }
                Some(c) => self.at += c.len_utf8(),
                None => break,
            }
        }
        self.triple = false;
    }

    // Flush the last line a text without a closing newline leaves in the buffer, and hand back its code view.
    fn finish(mut self) -> Code {
        if !self.ended && !self.text.is_empty() {
            let start = self.code.len();
            self.code.push_str(&std::mem::take(&mut self.line));
            self.spans.push((start, self.code.len()));
            self.carried.push(self.open);
        }
        Code {
            code: self.code,
            spans: self.spans,
            carried: self.carried,
        }
    }
}

// Blank one text, keeping its line count.
pub(crate) fn strip(text: &str) -> Code {
    let mut blank = Blank {
        text,
        at: 0,
        line: String::new(),
        open: false,
        depth: 0,
        triple: false,
        code: String::with_capacity(text.len()),
        spans: Vec::new(),
        carried: Vec::new(),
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

// Python's delimiters: a `#` comment, a quoted string, a triple-quoted string, and the brackets that fold a line.
fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '#' => {
            blank.skip_to_eol();
            blank.gap();
        }
        '"' | '\'' => {
            if blank.peek(1) == Some(c) && blank.peek(2) == Some(c) {
                blank.skip(3);
                blank.gap();
                blank.skip_triple(c);
            } else {
                blank.skip(1);
                blank.gap();
                blank.skip_quote(c);
            }
        }
        '(' | '[' | '{' => {
            blank.depth += 1;
            blank.hold(c);
        }
        ')' | ']' | '}' => {
            blank.depth = (blank.depth - 1).max(0);
            blank.hold(c);
        }
        _ => return false,
    }
    true
}

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["py", "pyi", "pyw"];

// Words that begin a piece: a definition, an import, or the script's own guard.
const HEADS: &[&str] = &["def", "class", "import", "from", "if"];

// Words that open a block inside a long definition.
const CONTROL: &[&str] = &[
    "if", "elif", "else", "for", "while", "try", "except", "finally", "with", "match",
];

// A definition at least this long hands out key lines inside its own body.
const LONG: usize = 15;

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let code = strip(text);
    let mut table = Table::new(code.len(), &LANGUAGE);
    let indent = indents(&code);
    pieces(&code, &indent, &mut table);
    control(&code, &indent, &mut table);
    table
}

// The kind of piece a line opens: the head word of its label, so `async def` reads `def`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| HEADS.contains(word))
}

// How far each line is pushed in; `None` for a blank line, a comment, or a folded continuation.
fn indents(code: &Code) -> Vec<Option<usize>> {
    (0..code.len())
        .map(|at| {
            if code.carried(at) {
                return None;
            }
            let line = code.at(at);
            if line.trim().is_empty() {
                return None;
            }
            Some(line.len() - line.trim_start().len())
        })
        .collect()
}

// Every definition, import, script guard and decorator block.
fn pieces(code: &Code, indent: &[Option<usize>], table: &mut Table) {
    let sig: Vec<usize> = (0..indent.len())
        .filter(|at| indent[*at].is_some())
        .collect();
    let mut k = 0usize;
    while k < sig.len() {
        let at = sig[k];
        let text = code.at(at).trim_start();
        if text.starts_with('@') {
            // Decorators stand together: the run's first and last lines are key, and it binds nothing.
            let mut last = at;
            while k + 1 < sig.len() && code.at(sig[k + 1]).trim_start().starts_with('@') {
                k += 1;
                last = sig[k];
            }
            table.span(at, extend_carried(code, last), None, None);
            k += 1;
            continue;
        }
        let Some(kind) = head_of(text) else {
            k += 1;
            continue;
        };
        let depth = indent[at].unwrap_or(0);
        if kind == "if" && depth > 0 {
            k += 1;
            continue;
        }
        let stop = extend_carried(code, end_of(&sig[k..], at, depth, indent));
        let header = header_text(code, at);
        table.span(at, stop, Some(label_of(text, kind)), Some(header));
        k += 1;
    }
}

fn extend_carried(code: &Code, mut last: usize) -> usize {
    while last + 1 < code.len() && code.carried(last + 1) {
        last += 1;
    }
    last
}

fn end_of(rest: &[usize], at: usize, depth: usize, indent: &[Option<usize>]) -> usize {
    let mut last = at;
    for line in rest.iter().copied().skip(1) {
        if indent[line].is_some_and(|own| own <= depth) {
            break;
        }
        last = line;
    }
    last
}

// The head word of a statement, once nothing else stands in front of it.
fn head_of(code: &str) -> Option<&'static str> {
    let first = code.split_whitespace().next()?;
    if first == "async" {
        // `async def` and `async for` both carry their own head word behind it.
        let second = code.split_whitespace().nth(1)?;
        return HEADS
            .iter()
            .copied()
            .find(|head| *head == second && *head == "def");
    }
    let word = first.trim_end_matches('(').trim_end_matches(':');
    HEADS.iter().copied().find(|head| *head == word)
}

// The label a piece carries: the words in front of its head, then the head itself.
fn label_of(code: &str, kind: &'static str) -> String {
    if kind == "def" && code.split_whitespace().next() == Some("async") {
        return "async def".to_string();
    }
    kind.to_string()
}

// A piece's header, folded lines joined and the block's own colon dropped.
fn header_text(code: &Code, at: usize) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let mut line = at;
    loop {
        parts.push(code.at(line).trim());
        let next = line + 1;
        if !code.carried(next) {
            break;
        }
        line = next;
    }
    let joined = parts.join(" ");
    let joined = joined.trim().trim_end_matches(':').trim_end();
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

// The blocks inside a long definition: its body's own first level, when the definition is long.
fn control(code: &Code, indent: &[Option<usize>], table: &mut Table) {
    let pieces: Vec<(usize, usize)> = table
        .pieces()
        .into_iter()
        .filter(|(_, line)| shape(line) == Some("def"))
        .filter_map(|(at, _)| table.end(at).map(|end| (at, end)))
        .collect();
    for (at, end) in pieces {
        if end <= at + LONG {
            continue;
        }
        let Some(depth) = indent.get(at).copied().flatten() else {
            continue;
        };
        let body = (at + 1..=end)
            .filter_map(|n| indent.get(n).copied().flatten().map(|own| (n, own)))
            .filter(|(_, own)| *own > depth)
            .min_by_key(|(_, own)| *own)
            .map(|(_, own)| own);
        let Some(body) = body else {
            continue;
        };
        for n in (at + 1)..=end {
            let line = code.at(n);
            if indent.get(n).copied().flatten() != Some(body) || table.key(n) {
                continue;
            }
            if !control_head(line.trim_start()) {
                continue;
            }
            let stop = extend_carried(
                code,
                end_of(&(n..=end).collect::<Vec<_>>(), n, body, indent),
            );
            table.span(n, stop, None, None);
        }
    }
}

// Whether a body line opens a block of its own.
fn control_head(code: &str) -> bool {
    let mut words = code.split_whitespace();
    let first = words.next().unwrap_or("");
    if first == "async" {
        return matches!(
            words.next().unwrap_or("").trim_end_matches(':'),
            "for" | "with"
        );
    }
    let word = first.trim_end_matches(':');
    CONTROL.contains(&word)
}
