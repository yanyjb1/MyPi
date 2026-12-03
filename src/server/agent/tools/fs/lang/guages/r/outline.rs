// The R scan: comments and strings blanked, braces paired, line count unchanged.
// The R sorter: which lines are key, what each piece is, and where its block ends.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The code view of one text: comments and literals blanked, code kept, its lines as slices of one buffer.
struct Code {
    code: String,
    spans: Vec<(usize, usize)>,
}

impl Code {
    // The code of one line by its 0-based index.
    fn at(&self, i: usize) -> &str {
        self.get(i).unwrap_or("")
    }

    // The code of one line, or nothing when the text holds fewer.
    fn get(&self, i: usize) -> Option<&str> {
        self.spans.get(i).map(|&(a, b)| &self.code[a..b])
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
    code: String,
    spans: Vec<(usize, usize)>,
    // The byte the current line opened at.
    head: usize,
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
                None => return,
            }
        }
    }

    fn hold(&mut self, c: char) {
        self.code.push(c);
        self.at += c.len_utf8();
    }

    // The blank left where a comment or a literal stood.
    fn gap(&mut self) {
        if !self.code[self.head..].ends_with(' ') {
            self.code.push(' ');
        }
    }

    fn eol(&mut self) {
        self.spans.push((self.head, self.code.len()));
        self.head = self.code.len();
        self.skip(1);
    }

    fn skip_to_eol(&mut self) {
        self.at = self.text[self.at..]
            .find('\n')
            .map_or(self.text.len(), |n| self.at + n);
    }

    // Step past a quoted literal: a backslash holds the next character, and a literal left open ends at its line.
    fn skip_quote(&mut self, close: char) {
        loop {
            let Some(n) = self.text[self.at..].find(|c| c == '\n' || c == '\\' || c == close)
            else {
                self.at = self.text.len();
                return;
            };
            self.at += n;
            match self.peek(0) {
                Some('\n') => return,
                Some('\\') => self.skip(2),
                _ => {
                    self.skip(1);
                    return;
                }
            }
        }
    }

    fn finish(mut self) -> Code {
        if !self.ended && !self.text.is_empty() {
            self.spans.push((self.head, self.code.len()));
        }
        Code {
            code: self.code,
            spans: self.spans,
        }
    }
}

// A byte order mark leads a file an editor on Windows wrote; it belongs to no line of code.
fn body(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

// Blank one text, keeping its line count. A backtick name stays code: it names a binding, not a value.
fn strip(text: &str) -> Code {
    let mut blank = Blank {
        text,
        at: 0,
        code: String::with_capacity(text.len()),
        spans: Vec::new(),
        head: 0,
        ended: text.ends_with('\n'),
    };
    while let Some(c) = blank.peek(0) {
        if c == '\n' {
            blank.eol();
            continue;
        }
        match c {
            '#' => {
                blank.skip_to_eol();
                blank.gap();
            }
            '"' | '\'' => {
                blank.skip(1);
                blank.gap();
                blank.skip_quote(c);
            }
            _ => blank.hold(c),
        }
    }
    blank.finish()
}

// How the brackets of one text pair up, and the depth every line opens at.
struct Frames {
    braces: Vec<Option<usize>>,
    parens: Vec<Option<usize>>,
    depth: Vec<i64>,
}

// One walk over every char of the code: each opening line's closing line, wider pair kept where a line opens twice.
fn frames(code: &Code) -> Frames {
    let mut braces: Vec<Option<usize>> = vec![None; code.len()];
    let mut parens: Vec<Option<usize>> = vec![None; code.len()];
    let mut open_braces: Vec<usize> = Vec::new();
    let mut open_parens: Vec<usize> = Vec::new();
    let mut depth: Vec<i64> = Vec::with_capacity(code.len());
    let mut brace = 0i64;
    let mut paren = 0i64;
    for at in 0..code.len() {
        depth.push(brace + paren);
        for ch in code.at(at).chars() {
            match ch {
                '{' => {
                    brace += 1;
                    open_braces.push(at);
                }
                '}' => {
                    brace = (brace - 1).max(0);
                    pair(&mut open_braces, &mut braces, at);
                }
                '(' => {
                    paren += 1;
                    open_parens.push(at);
                }
                ')' => {
                    paren = (paren - 1).max(0);
                    pair(&mut open_parens, &mut parens, at);
                }
                _ => {}
            }
        }
    }
    Frames {
        braces,
        parens,
        depth,
    }
}

// Close the innermost opener recorded, keeping the widest pair when the line opens more than once.
fn pair(open: &mut Vec<usize>, out: &mut [Option<usize>], at: usize) {
    let Some(opened) = open.pop() else {
        return;
    };
    if let Some(slot) = out.get_mut(opened) {
        *slot = Some(slot.map_or(at, |held| held.max(at)));
    }
}

// The suffixes this sorter answers to. R's own convention is the upper-case `.R`, and lower case is written too.
pub(crate) const SUFFIXES: &[&str] = &["R", "r"];

// A definition whose value is written on its own line: the words a binding may put on the right.
const MAKERS: &[&str] = &["function", "\\(", "R6Class", "setRefClass"];

// A definition written as a bare call, its name inside the call instead of left of an assignment.
const CALLS: &[&str] = &["setClass", "setGeneric", "setMethod", "setRefClass"];

// A block that stands at the file's own level without binding anything.
const BLOCKS: &[&str] = &["if", "for", "while", "repeat"];

// One file's line table. Only the file's own level is a piece: a definition inside a call or a body belongs to whatever holds it.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let text = body(text);
    let code = strip(text);
    let frames = frames(&code);
    let mut table = Table::new(text.lines().count(), &LANGUAGE);
    let mut raw = text.lines();
    for at in 0..code.len() {
        let raw_line = raw.next().unwrap_or("");
        let trimmed = code.at(at).trim_start();
        if frames.depth[at] != 0 || trimmed.is_empty() || trimmed.starts_with('}') {
            continue;
        }
        let Some((kind, name)) = kind_of(trimmed) else {
            continue;
        };
        let close = span(&code, &frames, at);
        // An `if` handed over to an `else` is one piece: the branch after it belongs to the same block.
        let close = if kind == "if" {
            else_tail(&code, &frames.braces, close)
        } else {
            close
        };
        let exact = header_text(&code, raw_line, at, close, kind);
        let label = match name {
            Some(name) => format!("{name} {kind}"),
            None => kind.to_string(),
        };
        table.span(at, close, Some(label), Some(exact));
    }
    table
}

// The kind of piece a line opens, in R's own words.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let word = label.split_whitespace().last()?;
    match word {
        "function" | r"\(" => Some("function"),
        "R6Class" | "setRefClass" | "setClass" | "setGeneric" | "setMethod" => Some("class"),
        other => BLOCKS.iter().copied().find(|head| *head == other),
    }
}

// The name a piece binds, read back from the label `shape` was handed.
pub(super) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let name = label.rsplit_once(' ')?.0;
    (!name.is_empty()).then_some(name)
}

// What a line opens, and what it binds: a definition on the right of an assignment, a call that defines in its own name, or a block that binds nothing.
fn kind_of(line: &str) -> Option<(&'static str, Option<String>)> {
    for head in CALLS {
        let Some(rest) = line.strip_prefix(*head) else {
            continue;
        };
        if rest.trim_start().starts_with('(') {
            return Some((head, None));
        }
    }
    for head in BLOCKS {
        let Some(rest) = line.strip_prefix(*head) else {
            continue;
        };
        let opens = rest.starts_with(' ') || rest.starts_with('(');
        if opens && (*head != "repeat" || rest.trim_start().starts_with('{')) {
            return Some((head, None));
        }
    }
    let (left, right) = assignment(line)?;
    let right = right.trim_start();
    let kind = MAKERS.iter().copied().find(|maker| {
        right.starts_with(maker)
            && (maker.ends_with('(') || right[maker.len()..].trim_start().starts_with('('))
    })?;
    let name = binding(left)?;
    Some((kind, Some(name)))
}

// The two sides of an assignment: `a <- b`, `a = b`, with the assignment's own arrow left off the right.
fn assignment(line: &str) -> Option<(&str, &str)> {
    let at = line.find("<-").or_else(|| line.find('='))?;
    let right = line[at..].trim_start_matches(['<', '=', '-']);
    Some((&line[..at], right))
}

// The name an assignment binds, when the left side is one name.
fn binding(left: &str) -> Option<String> {
    let name = left.trim();
    // A backtick name may hold anything but a backtick: `odd name` binds one name like any other.
    if let Some(inner) = name
        .strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
    {
        return (!inner.is_empty() && !inner.contains('`')).then(|| inner.to_string());
    }
    let ok = !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '.' || c == '_')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'));
    ok.then(|| name.to_string())
}

// The line a piece ends on: the widest body or call it opens, or the line it stands whole on.
fn span(code: &Code, frames: &Frames, at: usize) -> usize {
    let tail = frames.parens.get(at).copied().flatten().unwrap_or(at);
    let mut end = tail;
    for line in at..=tail {
        if let Some(close) = frames.braces.get(line).copied().flatten() {
            end = end.max(close);
        }
    }
    if end > tail {
        return end;
    }
    // A body written on the line below the header still belongs to this piece, blank lines aside.
    let mut line = tail + 1;
    while code.get(line).is_some_and(|text| text.trim().is_empty()) {
        line += 1;
    }
    if code
        .get(line)
        .is_some_and(|text| text.trim_start().starts_with('{'))
    {
        return frames.braces.get(line).copied().flatten().unwrap_or(line);
    }
    end
}

// An `if` that hands over to an `else` runs to the end of every branch it names, wherever that branch starts.
fn else_tail(code: &Code, braces: &[Option<usize>], close: usize) -> usize {
    let mut end = close;
    loop {
        // The hand-over stands on the closing brace's own line, or on the first line of code after it.
        let branch = if hands_over(code.at(end)) {
            end
        } else {
            let Some(next) = next_code(code, end + 1) else {
                return end;
            };
            if !hands_over(code.at(next)) {
                return end;
            }
            // A bare `else` hands over to the body written under it.
            if code.at(next).trim() == "else" {
                next_code(code, next + 1).unwrap_or(next)
            } else {
                next
            }
        };
        let Some(closed) = braces.get(branch).copied().flatten() else {
            return end;
        };
        // A whole `if` on one line has no further branch to reach.
        if closed <= end {
            return end;
        }
        end = closed;
    }
}

// Whether a line hands over to an `else`, either as its own word or right after a closing brace.
fn hands_over(line: &str) -> bool {
    let line = line.trim_start();
    let Some(at) = line.find("else") else {
        return false;
    };
    let before = line[..at].trim_end();
    let opens = at == 0 || before.ends_with('}');
    let after = &line[at + "else".len()..];
    opens && (after.is_empty() || after.starts_with([' ', '(', '{']))
}

// The next line that holds any code, blank lines passed over.
fn next_code(code: &Code, from: usize) -> Option<usize> {
    (from..code.len()).find(|at| !code.at(*at).trim().is_empty())
}

// A piece's own header, folded over the lines it continues onto, the body's opener dropped.
fn header_text(code: &Code, raw: &str, at: usize, close: usize, kind: &str) -> String {
    // A call's own line names it whole; only a definition spelled `function` or `\(` runs its signature over several lines.
    if kind != "function" {
        return raw.trim().to_string();
    }
    let mut folded = String::new();
    let mut depth = 0i64;
    for line in at..=close {
        let Some(code_line) = code.get(line) else {
            break;
        };
        let piece = code_line.trim();
        // The body's opener ends the header; what a signature holds after it is the body.
        let cut = piece.find('{');
        let head = cut.map_or(piece, |at| piece[..at].trim_end()).trim();
        if !head.is_empty() {
            if !folded.is_empty() {
                folded.push(' ');
            }
            folded.push_str(head);
        }
        if cut.is_some() {
            break;
        }
        for ch in code_line.chars() {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
        }
        // The signature closes with the paren that brings the depth back to nought.
        if depth <= 0 {
            break;
        }
    }
    tidy(&folded)
}

// A header's own spacing: one space where a fold met the text, none inside the signature's brackets.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        if !out.is_empty() {
            let holds = matches!(out.chars().next_back(), Some('(' | '['));
            let meets = matches!(word.chars().next(), Some(')' | ']' | ','));
            if !holds && !meets {
                out.push(' ');
            }
        }
        out.push_str(word);
    }
    out
}
