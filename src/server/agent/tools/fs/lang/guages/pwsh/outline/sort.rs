// The PowerShell sorter: which lines are key, what each piece is, and where its brace body ends.

use crate::server::agent::tools::fs::lang::{Ink, Line, Table};

use super::Read;

// One control block of a file: the word that opened it, the line it opened on, and the line its brace closed on.
#[derive(Clone, Copy)]
pub(super) struct Block {
    pub(super) open: usize,
    pub(super) close: usize,
}

// Every matched `{` … `}` in a text: the line and char its opener sits at, and the line its closer ends on.
fn braces(code: &[String]) -> Vec<(usize, usize, usize)> {
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (line, text) in code.iter().enumerate() {
        for (col, ch) in text.chars().enumerate() {
            match ch {
                '{' => stack.push((line, col)),
                '}' => {
                    if let Some((open, at)) = stack.pop() {
                        out.push((open, at, line));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

// The closer line of the brace opened at one position.
fn close_at(pairs: &[(usize, usize, usize)], line: usize, col: usize) -> Option<usize> {
    pairs
        .iter()
        .find(|(open, at, _)| *open == line && *at == col)
        .map(|(_, _, close)| *close)
}

// The `{` that opens the body of a head on this line: here when it stands here, else the first line of code after it that opens with one.
fn body_brace(code: &[String], head: usize) -> Option<(usize, usize)> {
    if let Some(col) = code[head].chars().position(|c| c == '{') {
        return Some((head, col));
    }
    let mut line = head + 1;
    while let Some(text) = code.get(line) {
        let text = text.trim();
        if text.is_empty() {
            line += 1;
            continue;
        }
        if text.starts_with('{') {
            return code[line]
                .chars()
                .position(|c| c == '{')
                .map(|col| (line, col));
        }
        return None;
    }
    None
}

// Every control block a text opens, in the order it closes.
pub(super) fn blocks(code: &[String]) -> Vec<Block> {
    let pairs = braces(code);
    let mut out: Vec<Block> = Vec::new();
    for (at, line) in code.iter().enumerate() {
        if control_word(line).is_none() {
            continue;
        };
        let Some((open, col)) = body_brace(code, at) else {
            continue;
        };
        let Some(close) = close_at(&pairs, open, col) else {
            continue;
        };
        out.push(Block { open: at, close });
    }
    out
}

// The control word a line opens with, when it opens one.
fn control_word(line: &str) -> Option<&'static str> {
    let text = line.trim_start();
    let word: String = text
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    match word.as_str() {
        "if" => Some("if"),
        "elseif" => Some("elseif"),
        "else" => Some("else"),
        "foreach" => Some("foreach"),
        "for" => Some("for"),
        "while" => Some("while"),
        "do" => Some("do"),
        "switch" => Some("switch"),
        "try" => Some("try"),
        "catch" => Some("catch"),
        "finally" => Some("finally"),
        "trap" => Some("trap"),
        "begin" => Some("begin"),
        "process" => Some("process"),
        "end" => Some("end"),
        _ => None,
    }
}

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// Every function, filter, workflow, class and enum: the line it opens on, the line its body closes on, and the name it binds.
pub(super) fn pieces(raw: &[&str], code: &[String], table: &mut Table) {
    let pairs = braces(code);
    for (at, line) in code.iter().enumerate() {
        let Some((kind, name)) = head_of(line) else {
            continue;
        };
        let label = Some(format!("{name} {kind}"));
        let Some((open, col)) = body_brace(code, at) else {
            table.span(at, at, label, Some(name));
            continue;
        };
        let Some(close) = close_at(&pairs, open, col) else {
            table.span(at, at, label, Some(name));
            continue;
        };
        let exact = header(raw, at, open);
        table.span(at, close, label, Some(exact));
    }
}

// Comment runs: their first and last lines are key, whatever they hold. A line whose code is blank and whose text carries a comment is one.
pub(super) fn hats(raw: &[&str], read: &Read, table: &mut Table) {
    let n = raw.len();
    let note = |at: usize| {
        read.lits
            .iter()
            .any(|lit| lit.line == at && matches!(lit.ink, Ink::Comment))
            && read.code.get(at).is_none_or(|code| code.trim().is_empty())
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
pub(super) fn control(blocks: &[Block], table: &mut Table) {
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

// The kind and name a line opens as a piece; `None` when the line opens none.
fn head_of(line: &str) -> Option<(&'static str, String)> {
    let text = line.trim_start();
    let (kind, rest) = if let Some(rest) = strip_word(text, "function") {
        ("fn", rest)
    } else if let Some(rest) = strip_word(text, "filter") {
        ("fn", rest)
    } else if let Some(rest) = strip_word(text, "workflow") {
        ("fn", rest)
    } else if let Some(rest) = strip_word(text, "class") {
        ("class", rest)
    } else if let Some(rest) = strip_word(text, "enum") {
        ("enum", rest)
    } else {
        return None;
    };
    let name: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_alphanumeric() || "_-.:".contains(*c))
        .collect();
    if name.is_empty() {
        return None;
    }
    Some((kind, name))
}

// The text after one leading keyword, when the keyword stands whole at the head of the line.
fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    rest.starts_with([' ', '\t', '(']).then_some(rest)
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

// The kind of piece a line opens: a function, a class or an enum, in this language's own words.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label
        .split_whitespace()
        .find(|word| matches!(*word, "fn" | "class" | "enum"))
}
