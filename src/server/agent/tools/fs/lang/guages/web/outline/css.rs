// CSS: its own scanner, and the sorter that reads its rule blocks and its at-rule blocks.

use super::super::LANGUAGE;
use crate::server::agent::tools::fs::lang::Table;

// One text read by the scan: its code as slices of one buffer, the braces that shape it left to right, and which lines carry code of their own.
pub(crate) struct Scanned {
    code: String,
    spans: Vec<(usize, usize)>,

    // One entry per line, left to right: the column where a brace opens, closes, or a declaration ends.
    events: Vec<(usize, usize, u8)>,
    marks: Vec<usize>,

    // One entry per line: whether the line carries code, or only the inside of a comment or a string.
    live: Vec<bool>,
}

impl Scanned {
    // The code of one line by its 0-based index.
    pub(crate) fn at(&self, i: usize) -> &str {
        self.spans.get(i).map_or("", |&(a, b)| &self.code[a..b])
    }

    // How many lines the text holds.
    pub(crate) fn len(&self) -> usize {
        self.spans.len()
    }

    // Whether the line at `i` carries code of its own.
    pub(crate) fn live(&self, i: usize) -> bool {
        self.live.get(i).copied().unwrap_or(false)
    }

    // The braces of one line, left to right, as the column each stands on.
    fn events(&self, i: usize) -> impl Iterator<Item = (usize, char)> + '_ {
        let start = if i == 0 {
            0
        } else {
            self.marks.get(i - 1).copied().unwrap_or(0)
        };
        let end = self.marks.get(i).copied().unwrap_or(start);
        self.events[start..end]
            .iter()
            .map(|&(_, column, ch)| (column, ch as char))
    }
}

// One text being blanked: a `&str` cursor over the source, and one running buffer of its code and of its braces.
struct Blank<'a> {
    text: &'a str,
    at: usize,
    line: String,
    events: Vec<(usize, u8)>,
    column: usize,

    // Whether this line has written a code character yet.
    live: bool,
    core: Vec<bool>,
    code: String,
    spans: Vec<(usize, usize)>,
    all: Vec<(usize, usize, u8)>,
    marks: Vec<usize>,
    ended: bool,
}

impl<'a> Blank<'a> {
    fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    fn skip(&mut self, n: usize) {
        for _ in 0..n {
            match self.text[self.at..].chars().next() {
                Some(c) => self.at += c.len_utf8(),
                None => break,
            }
        }
    }

    fn hold(&mut self, c: char) {
        if !c.is_whitespace() {
            self.live = true;
        }
        if matches!(c, '{' | '}' | ';') {
            self.events.push((self.column, c as u8));
        }
        self.line.push(c);
        self.column += 1;
        self.at += c.len_utf8();
    }

    // The blank left where a comment or a string stood.
    fn gap(&mut self) {
        if !self.line.ends_with(' ') {
            self.line.push(' ');
            self.column += 1;
        }
    }

    fn eol(&mut self) {
        let start = self.code.len();
        self.code.push_str(&std::mem::take(&mut self.line));
        self.spans.push((start, self.code.len()));
        let row = self.spans.len() - 1;
        for &(column, c) in &self.events {
            self.all.push((row, column, c));
        }
        self.marks.push(self.all.len());
        self.events.clear();
        self.core.push(std::mem::replace(&mut self.live, false));
        self.at += 1;
        self.column = 0;
    }

    // Step past a quoted string; a CSS string ends at its own line even when it never closes.
    fn skip_quote(&mut self, close: char) {
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => return,
                Some('\\') => self.skip(2),
                Some(c) if c == close => {
                    self.at += 1;
                    return;
                }
                Some(c) => self.at += c.len_utf8(),
                None => return,
            }
        }
    }

    fn finish(mut self) -> Scanned {
        if !self.ended && !self.text.is_empty() {
            let start = self.code.len();
            self.code.push_str(&std::mem::take(&mut self.line));
            self.spans.push((start, self.code.len()));
            let row = self.spans.len() - 1;
            for &(column, c) in &self.events {
                self.all.push((row, column, c));
            }
            self.marks.push(self.all.len());
            self.core.push(self.live);
        }
        Scanned {
            code: self.code,
            spans: self.spans,
            events: self.all,
            marks: self.marks,
            live: self.core,
        }
    }
}

// Blank one text, keeping its line count.
pub(crate) fn strip(text: &str) -> Scanned {
    let mut blank = Blank {
        text,
        at: 0,
        line: String::new(),
        events: Vec::new(),
        column: 0,
        live: false,
        core: Vec::new(),
        code: String::with_capacity(text.len()),
        spans: Vec::new(),
        all: Vec::new(),
        marks: Vec::new(),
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

// CSS's delimiters: a comment, a string, and the braces a rule opens and closes.
fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '/' if blank.peek(1) == Some('*') => {
            blank.skip(2);
            while blank.at < blank.text.len()
                && !(blank.peek(0) == Some('*') && blank.peek(1) == Some('/'))
            {
                if blank.peek(0) == Some('\n') {
                    blank.eol();
                } else {
                    blank.skip(1);
                }
            }
            blank.skip(2);
            blank.gap();
        }
        '"' | '\'' => {
            blank.skip(1);
            blank.gap();
            blank.skip_quote(c);
        }
        '{' | '}' | ';' => blank.hold(c),
        _ => return false,
    }
    true
}

// The brace pairs of one text, as the lines they open and close on.
fn frames(scanned: &Scanned) -> Vec<(usize, usize)> {
    let mut stack: Vec<usize> = Vec::new();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for at in 0..scanned.len() {
        for (_, c) in scanned.events(at) {
            match c {
                '{' => stack.push(at),
                '}' => {
                    if let Some(open) = stack.pop() {
                        out.push((open, at));
                    }
                }
                _ => {}
            }
        }
    }
    out.sort_unstable();
    out
}

// One file's line table: every rule block and at-rule block, nested ones included. A block's head is its selector or at-rule; its declarations are ordinary lines.
pub(crate) fn table(text: &str) -> Table {
    let scanned = strip(text);
    let raw: Vec<&str> = text.lines().collect();
    let mut table = Table::new(scanned.len(), &LANGUAGE);
    for (open, close) in frames(&scanned) {
        let Some(head) = head_line(&scanned, open) else {
            continue;
        };
        let exact = head_text(&raw, head, open);

        if exact.is_empty() {
            continue;
        }
        let label = exact
            .split([' ', '(', ',', '{'])
            .next()
            .filter(|word| word.starts_with('@'))
            .unwrap_or("rule");
        table.span(head, close, Some(label.to_string()), Some(exact));
    }
    table
}

// The line a block's own head stands on: the line holding its opening brace, or the line just above it when the brace stands alone.
fn head_line(scanned: &Scanned, open: usize) -> Option<usize> {
    if !scanned
        .at(open)
        .trim()
        .trim_start_matches('{')
        .trim()
        .is_empty()
    {
        return Some(open);
    }
    if open == 0 {
        return None;
    }
    let code = scanned.at(open - 1).trim();
    (!code.is_empty() && !code.starts_with('}') && !code.starts_with('{')).then_some(open - 1)
}

// A block's head as it reads, taken from the file's own text so a quoted attribute keeps its quotes: its selector or at-rule, folded over the lines it runs onto.
fn head_text(raw: &[&str], at: usize, open: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    for line in at..=open {
        let Some(code) = raw.get(line) else {
            break;
        };
        let text = code.trim();
        let head = text.split('{').next().unwrap_or(text).trim();

        if !head.is_empty() {
            parts.push(head.to_string());
        }
        if text.contains('{') {
            break;
        }
    }
    parts
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

// Every stylesheet this file pulls in, as written, with the line it stands on. A path is a quoted string, which the scan blanks out, so the file's own text is read on the lines the scan found carrying code.
pub(crate) fn imports(scanned: &Scanned, text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (at, raw) in text.lines().enumerate() {
        if !scanned.live(at) {
            continue;
        }
        // The scan holds the line's own code with every comment and string blanked, so an `@import` behind a comment is still the first word of it; the path itself is a string it blanked, and is read from the file's own text.
        let code = scanned.at(at);
        if !code.trim_start().starts_with("@import") {
            continue;
        }
        let start = match raw.find("@import") {
            Some(start) => start + "@import".len(),
            None => continue,
        };
        let rest = raw[start..].trim_start();
        let rest = rest
            .strip_prefix("url(")
            .map(str::trim_start)
            .unwrap_or(rest);
        let rest = rest.trim_start_matches(['"', '\'']).trim_start();
        let end = rest
            .find(|c: char| c == '"' || c == '\'' || c == ')' || c == ';' || c.is_whitespace())
            .unwrap_or(rest.len());
        if end > 0 {
            out.push((at, rest[..end].to_string()));
        }
    }
    out
}

// The ids and classes one stylesheet's selectors name, with the line each rule opens on.
pub(crate) fn anchors(table: &Table) -> Vec<(char, String, usize)> {
    let mut out: Vec<(char, String, usize)> = Vec::new();
    for (at, line) in table.pieces() {
        let Some(exact) = line.exact.as_deref() else {
            continue;
        };
        for part in exact.split([',', ' ', '>', '+', '~', '(', ')']) {
            for (kind, name) in anchors_of(part) {
                if !out.contains(&(kind, name.clone(), at)) {
                    out.push((kind, name, at));
                }
            }
        }
    }
    out
}

// Every `.class` and `#id` a compound selector names, wherever it stands inside the piece.
fn anchors_of(part: &str) -> Vec<(char, String)> {
    let mut out = Vec::new();
    let mut chars = part.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if c != '#' && c != '.' {
            continue;
        }
        let mut name = String::new();
        while let Some((_, n)) = chars.peek() {
            if n.is_alphanumeric() || *n == '_' || *n == '-' {
                name.push(*n);
                chars.next();
            } else {
                break;
            }
        }
        if !name.is_empty() {
            out.push((c, name));
        }
    }
    out
}
