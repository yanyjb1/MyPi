// The Python scan: comments and strings blanked out, brackets tracked so a folded line is known.
// The Python sorter: which lines are key, what each piece is, and where its block ends.

use std::path::Path;
use std::sync::{LazyLock, Mutex};

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// One text read by the scan: every line's code, and which lines merely continue one opened above.
#[derive(Clone)]
pub(crate) struct Scanned {
    // Line count unchanged; a comment and a string stand as a blank.
    pub(crate) code: Vec<String>,

    // True for a line that opened inside a bracket or a triple-quoted string of a line above it.
    pub(crate) carried: Vec<bool>,
}

// One text being blanked.
struct Blank {
    chars: Vec<char>,
    at: usize,
    line: String,

    // This line began inside a bracket or a triple-quoted string opened above it.
    open: bool,
    depth: i64,

    // Inside a triple-quoted string this very moment.
    text: bool,
    code: Vec<String>,
    carried: Vec<bool>,
    ended: bool,
}

impl Blank {
    fn peek(&self, k: usize) -> Option<char> {
        self.chars.get(self.at + k).copied()
    }

    fn skip(&mut self, n: usize) {
        self.at = (self.at + n).min(self.chars.len());
    }

    fn hold(&mut self, c: char) {
        self.line.push(c);
        self.at += 1;
    }

    // The blank left where a comment or a string stood.
    fn gap(&mut self) {
        if !self.line.ends_with(' ') {
            self.line.push(' ');
        }
    }

    // End the current line and step over its newline; the next line knows what still holds it open.
    fn eol(&mut self) {
        self.code.push(std::mem::take(&mut self.line));
        self.carried.push(self.open);
        self.at += 1;
        self.open = self.depth > 0 || self.text;
    }

    fn skip_to_eol(&mut self) {
        while self.at < self.chars.len() && self.chars[self.at] != '\n' {
            self.at += 1;
        }
    }

    // Step past a one-line string: an escaped character holds nothing, an unclosed quote ends at the line.
    fn skip_quote(&mut self, close: char) {
        while self.at < self.chars.len() {
            match self.peek(0) {
                Some('\n') => return,
                Some('\\') => self.skip(2),
                Some(c) if c == close => {
                    self.at += 1;
                    return;
                }
                _ => self.at += 1,
            }
        }
    }

    // Step past a triple-quoted body; it may run over any number of lines.
    fn skip_triple(&mut self, quote: char) {
        self.text = true;
        while self.at < self.chars.len() {
            match self.peek(0) {
                Some('\n') => self.eol(),
                Some(c)
                    if c == quote && self.peek(1) == Some(quote) && self.peek(2) == Some(quote) =>
                {
                    self.at += 3;
                    self.text = false;
                    self.gap();
                    return;
                }
                _ => self.at += 1,
            }
        }
        self.text = false;
    }

    fn finish(mut self) -> Scanned {
        if !self.ended && !self.chars.is_empty() {
            self.code.push(std::mem::take(&mut self.line));
            self.carried.push(self.open);
        }
        Scanned {
            code: self.code,
            carried: self.carried,
        }
    }
}

// Blank one text, keeping its line count. One text is read once per process: the scan reads the text alone, and one graph query asks for the same file's text more than once.
pub(crate) fn strip(text: &str) -> Scanned {
    let key = (hash(text), text.len());
    if let Some(hit) = remembered(&key) {
        return hit;
    }
    let found = blank(text);
    remember(key, &found);
    found
}

// How many texts this process remembers.
const CACHE: usize = 16;

// The texts this process has already read, oldest first.
static MEMO: LazyLock<Mutex<Vec<((u64, usize), Scanned)>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

fn remembered(key: &(u64, usize)) -> Option<Scanned> {
    lock(&MEMO)
        .iter()
        .find(|(held, _)| held == key)
        .map(|(_, found)| found.clone())
}

fn remember(key: (u64, usize), found: &Scanned) {
    let mut held = lock(&MEMO);
    while held.len() >= CACHE {
        held.remove(0);
    }
    held.push((key, found.clone()));
}

// A lock that survives a panicking holder: the state behind it is a cache, never a promise.
fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// A text's content hash.
fn hash(text: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

// One text blanked, keeping its line count.
fn blank(text: &str) -> Scanned {
    let mut scan = Blank {
        chars: text.chars().collect(),
        at: 0,
        line: String::new(),
        open: false,
        depth: 0,
        text: false,
        code: Vec::new(),
        carried: Vec::new(),
        ended: text.ends_with('\n'),
    };
    while let Some(c) = scan.peek(0) {
        if c == '\n' {
            scan.eol();
            continue;
        }
        if token(&mut scan, c) {
            continue;
        }
        scan.hold(c);
    }
    scan.finish()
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
pub(crate) const SUFFIXES: &[&str] = &["py", "pyi"];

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
    let scanned = strip(text);
    let mut table = Table::new(scanned.code.len(), &LANGUAGE);
    let indent = indents(&scanned);
    pieces(&scanned, &indent, &mut table);
    control(&scanned, &indent, &mut table);
    table
}

// The kind of piece a line opens: the head word of its label, so `async def` reads `def`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| HEADS.contains(word))
}

// How far each line is pushed in; `None` for a blank line, a comment, or a folded continuation.
fn indents(scanned: &Scanned) -> Vec<Option<usize>> {
    scanned
        .code
        .iter()
        .enumerate()
        .map(|(at, code)| {
            if scanned.carried.get(at).copied().unwrap_or(false) {
                return None;
            }
            if code.trim().is_empty() {
                return None;
            }
            Some(code.len() - code.trim_start().len())
        })
        .collect()
}

// Every definition, import, script guard and decorator block.
fn pieces(scanned: &Scanned, indent: &[Option<usize>], table: &mut Table) {
    let sig: Vec<usize> = (0..indent.len())
        .filter(|at| indent[*at].is_some())
        .collect();
    let mut k = 0usize;
    while k < sig.len() {
        let at = sig[k];
        let code = scanned.code[at].trim_start();
        if code.starts_with('@') {
            // Decorators stand together: the run's first and last lines are key, and it binds nothing.
            let mut last = at;
            while k + 1 < sig.len() && scanned.code[sig[k + 1]].trim_start().starts_with('@') {
                k += 1;
                last = sig[k];
            }
            table.span(at, last, None, None);
            k += 1;
            continue;
        }
        let Some(kind) = head_of(code) else {
            k += 1;
            continue;
        };
        let depth = indent[at].unwrap_or(0);
        let stop = end_of(&sig[k..], at, depth, indent);
        let header = header_text(scanned, at);
        table.span(at, stop, Some(label_of(code, kind)), Some(header));
        k += 1;
    }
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
    if kind == "def" && code.starts_with("async ") {
        return "async def".to_string();
    }
    kind.to_string()
}

// A piece's header, folded lines joined and the block's own colon dropped.
fn header_text(scanned: &Scanned, at: usize) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let mut line = at;
    loop {
        parts.push(scanned.code[line].trim());
        let next = line + 1;
        if scanned.carried.get(next).copied() != Some(true) {
            break;
        }
        line = next;
    }
    let joined = parts.join(" ");
    let joined = joined.trim().trim_end_matches(':').trim_end();
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

// The blocks inside a long definition: its body's own first level, when the definition is long.
fn control(scanned: &Scanned, indent: &[Option<usize>], table: &mut Table) {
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
        for (n, code) in scanned.code.iter().enumerate().take(end + 1).skip(at + 1) {
            if indent.get(n).copied().flatten() != Some(body) || table.key(n) {
                continue;
            }
            if !control_head(code.trim_start()) {
                continue;
            }
            let stop = end_of(&(n..=end).collect::<Vec<_>>(), n, body, indent);
            table.span(n, stop, None, None);
        }
    }
}

// Whether a body line opens a block of its own.
fn control_head(code: &str) -> bool {
    let first = code.split_whitespace().next().unwrap_or("");
    let word = first.trim_end_matches(':');
    CONTROL.contains(&word)
}
