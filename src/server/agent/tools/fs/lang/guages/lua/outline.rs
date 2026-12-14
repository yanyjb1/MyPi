// The Lua scan: comments and strings blanked, long brackets paired.
// The Lua sorter: which lines are key, what each piece is, and where its block ends.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The code view of one text: comments and strings blanked to spaces, code kept, its lines as slices of one buffer.
struct Code {
    code: String,
    spans: Vec<(usize, usize)>,
}

impl Code {
    // The code of one line by its 0-based index.
    fn at(&self, i: usize) -> &str {
        self.spans.get(i).map_or("", |&(a, b)| &self.code[a..b])
    }

    // How many lines the text holds.
    fn len(&self) -> usize {
        self.spans.len()
    }
}

// One text being blanked: a `&str` cursor over the source, and one running buffer of its code.
struct Blank<'a> {
    text: &'a str,
    at: usize,
    line: String,
    code: String,
    spans: Vec<(usize, usize)>,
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

    // End the current line in the buffer and step over its newline.
    fn eol(&mut self) {
        let start = self.code.len();
        self.code.push_str(&std::mem::take(&mut self.line));
        self.spans.push((start, self.code.len()));
        self.at += 1;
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

    // Step past a one-line quoted body: an escaped character holds nothing, an unclosed quote ends at the line.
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

    // Step past a long body opening with `level` equals; it runs over any number of lines to a `]` of the same depth.
    fn skip_long(&mut self, level: usize) {
        while self.at < self.text.len() {
            match self.peek(0) {
                Some('\n') => self.eol(),
                Some(']') if self.close_here(level) => {
                    self.at += level + 2;
                    self.gap();
                    return;
                }
                Some(c) => self.at += c.len_utf8(),
                None => return,
            }
        }
    }

    // Whether a long body closes here: `]`, `level` equals, and `]`.
    fn close_here(&self, level: usize) -> bool {
        let mut k = 1;
        for _ in 0..level {
            if self.peek(k) != Some('=') {
                return false;
            }
            k += 1;
        }
        self.peek(k) == Some(']')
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

// Blank one text, keeping its line count.
fn strip(text: &str) -> Code {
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

// Lua's delimiters: a `--` comment, a long comment, a long string, and a quoted string. Every other char is code.
fn token(blank: &mut Blank, c: char) -> bool {
    match c {
        '-' if blank.peek(1) == Some('-') => {
            blank.skip(2);
            match long_open(blank) {
                Some(level) => {
                    blank.skip(level + 2);
                    blank.gap();
                    blank.skip_long(level);
                }
                None => {
                    blank.skip_to_eol();
                    blank.gap();
                }
            }
        }
        '[' => match long_open(blank) {
            Some(level) => {
                blank.skip(level + 2);
                blank.gap();
                blank.skip_long(level);
            }
            None => return false,
        },
        '"' | '\'' => {
            blank.skip(1);
            blank.gap();
            blank.skip_quote(c);
        }
        _ => return false,
    }
    true
}

// The `=` level of a long bracket opening at the cursor, when the cursor stands on its first `[`.
fn long_open(blank: &Blank) -> Option<usize> {
    let mut k = 1;
    while blank.peek(k) == Some('=') {
        k += 1;
    }
    (blank.peek(k) == Some('[')).then_some(k - 1)
}

// One keyword block: the line it opened on, the line its `end` or `until` stands on, the name a function binds, and whether a skeleton draws it.
struct Block {
    open: usize,
    close: usize,
    name: String,
    function: bool,
}

// Every block one text opens, matched by keyword; a block left open ends on its own opening line.
fn blocks(code: &Code) -> Vec<Block> {
    let mut stack: Vec<Block> = Vec::new();
    let mut out: Vec<Block> = Vec::new();
    // A `for`/`while` header stands open until its own `do`, which belongs to that block and opens no other.
    let mut need_do = false;
    for at in 0..code.len() {
        for word in words(code.at(at)) {
            match word {
                "function" => stack.push(Block {
                    open: at,
                    close: at,
                    name: function_name(code.at(at)),
                    function: true,
                }),
                "if" | "repeat" | "for" | "while" => {
                    stack.push(Block {
                        open: at,
                        close: at,
                        name: String::new(),
                        function: false,
                    });
                    if word == "for" || word == "while" {
                        need_do = true;
                    }
                }
                "do" => {
                    if need_do {
                        need_do = false;
                    } else {
                        stack.push(Block {
                            open: at,
                            close: at,
                            name: String::new(),
                            function: false,
                        });
                    }
                }
                "end" | "until" => {
                    if let Some(mut held) = stack.pop() {
                        held.close = at;
                        out.push(held);
                    }
                }
                _ => {}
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

// One line as bare words, read off the blanked code so a keyword inside a string or comment is no word.
fn words(line: &str) -> Vec<&str> {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect()
}

// The name a `function` line binds: the dotted path after the keyword, or the token a `name = function` assignment carries.
fn function_name(line: &str) -> String {
    let code = line.trim();
    if let Some(after) = keyword_at(code) {
        let rest = code[after..].trim_start();
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':'))
            .collect();
        if !name.is_empty() {
            return name;
        }
    }
    if let Some((left, _)) = code.split_once('=') {
        if let Some(word) = left.split_whitespace().last() {
            let name = word.split(['.', ':']).next_back().unwrap_or(word).trim();
            if !name.is_empty() {
                return name.to_string();
            }
        }
    }
    String::new()
}

// Where the whole word `function` stands in `code`, past its end; `None` when it stands nowhere as its own word.
fn keyword_at(code: &str) -> Option<usize> {
    let bytes = code.as_bytes();
    let mut from = 0;
    while let Some(rel) = code[from..].find("function") {
        let at = from + rel;
        let before = at == 0 || !is_ident(bytes[at - 1]);
        let end = at + "function".len();
        let after = end >= bytes.len() || !is_ident(bytes[end]);
        if before && after {
            return Some(end);
        }
        from = end;
    }
    None
}

// Whether one byte may stand inside an identifier.
fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let code = strip(text);
    let mut table = Table::new(code.len(), &LANGUAGE);
    let blocks = blocks(&code);
    pieces(&blocks, &mut table);
    control(&blocks, &mut table);
    table
}

// The kind of piece a line opens: a function, in this language's own word for it.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

// Every function, drawn as a piece with the name it binds.
fn pieces(blocks: &[Block], table: &mut Table) {
    for block in blocks {
        if !block.function {
            continue;
        }
        let exact = if block.name.is_empty() {
            "function".to_string()
        } else {
            block.name.clone()
        };
        table.span(
            block.open,
            block.close,
            Some("function".to_string()),
            Some(exact),
        );
    }
}

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// A long function's own blocks: the branches and loops of its body.
fn control(blocks: &[Block], table: &mut Table) {
    let long: Vec<(usize, usize)> = table
        .pieces()
        .into_iter()
        .filter(|(_, line)| shape(line) == Some("function"))
        .filter_map(|(at, _)| table.end(at).map(|end| (at, end)))
        .collect();
    for (head, close) in long {
        if close <= head + LONG {
            continue;
        }
        for block in blocks {
            if block.function || block.open <= head || block.open >= close || table.key(block.open)
            {
                continue;
            }
            table.span(block.open, block.close.min(close), None, None);
        }
    }
}

// The suffixes this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["lua"];
