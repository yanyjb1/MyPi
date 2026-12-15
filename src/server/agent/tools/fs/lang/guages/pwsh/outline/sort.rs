// The PowerShell sorter: which lines are key, what each piece is, and where its brace body ends.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Ink, Line, Table};

use super::{Code, Read, read};

// The suffixes this sorter answers to: a script, a module body, and a module manifest.
pub(crate) const SUFFIXES: &[&str] = &["ps1", "psm1", "psd1"];

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let read = read(text);
    let pairs = braces(&read.code);
    let blocks = blocks(&read.code, &pairs);
    let mut table = Table::new(raw.len(), &super::super::LANGUAGE);
    pieces(&raw, &read.code, &pairs, &mut table);
    hats(&raw, &read, &mut table);
    control(&blocks, &mut table);
    table
}

// The name a piece binds, read back from the label `shape` was handed.
pub(crate) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let name = label.rsplit_once(' ')?.0;
    (!name.is_empty()).then_some(name)
}

// One control block of a file: the word that opened it, the line it opened on, and the line its brace closed on.
#[derive(Clone, Copy)]
pub(super) struct Block {
    pub(super) open: usize,
    pub(super) close: usize,
}

// Every matched `{` … `}` in a text: the line and char its opener sits at, and the line its closer ends on.
fn braces(code: &Code) -> Vec<(usize, usize, usize)> {
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for line in 0..code.len() {
        for (col, ch) in code.at(line).chars().enumerate() {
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
fn body_brace(code: &Code, head: usize) -> Option<(usize, usize)> {
    if let Some(col) = code.at(head).chars().position(|c| c == '{') {
        return Some((head, col));
    }
    let mut line = head + 1;
    while line < code.len() {
        let text = code.at(line).trim();
        if text.is_empty() {
            line += 1;
            continue;
        }
        if text.starts_with('{') {
            return code
                .at(line)
                .chars()
                .position(|c| c == '{')
                .map(|col| (line, col));
        }
        return None;
    }
    None
}

// Every control block a text opens, in the order it closes.
fn blocks(code: &Code, pairs: &[(usize, usize, usize)]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for at in 0..code.len() {
        if !has_control_word(code.at(at)) {
            continue;
        }
        let Some((open, col)) = body_brace(code, at) else {
            continue;
        };
        let Some(close) = close_at(pairs, open, col) else {
            continue;
        };
        out.push(Block { open: at, close });
    }
    out
}

const CONTROL_WORDS: &[&str] = &[
    "if", "elseif", "else", "foreach", "for", "while", "do", "switch", "try", "catch", "finally",
    "trap", "begin", "process", "end",
];

// Whether a line opens with a PowerShell control keyword (case-insensitive).
fn has_control_word(line: &str) -> bool {
    let text = line.trim_start();
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    let word = &text[..end];
    CONTROL_WORDS.iter().any(|kw| kw.eq_ignore_ascii_case(word))
}

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// Every function, filter, workflow, class and enum: the line it opens on, the line its body closes on, and the name it binds.
fn pieces(raw: &[&str], code: &Code, pairs: &[(usize, usize, usize)], table: &mut Table) {
    for at in 0..code.len() {
        let Some((kind, name)) = head_of(code.at(at)) else {
            continue;
        };
        let label = Some(format!("{name} {kind}"));
        let Some((open, col)) = body_brace(code, at) else {
            table.span(at, at, label, Some(name));
            continue;
        };
        let Some(close) = close_at(pairs, open, col) else {
            table.span(at, at, label, Some(name));
            continue;
        };
        let exact = header(raw, at, open);
        table.span(at, close, label, Some(exact));
    }
}

// Comment runs: their first and last lines are key, whatever they hold. A line whose code is blank and whose text carries a comment is one.
fn hats(raw: &[&str], read: &Read, table: &mut Table) {
    let n = raw.len();
    let note = |at: usize| {
        read.lit_slice(at)
            .iter()
            .any(|lit| matches!(lit.ink, Ink::Comment))
            && read.code.at(at).trim().is_empty()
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

// The text after one leading keyword (case-insensitive), when the keyword stands whole at the head of the line.
fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len())?;
    head.eq_ignore_ascii_case(word)
        .then(|| &text[word.len()..])
        .filter(|rest| rest.starts_with([' ', '\t', '(']))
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
