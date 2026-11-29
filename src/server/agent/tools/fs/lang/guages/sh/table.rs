// The shell sorter: which lines are key, what each piece is, and where its body ends.

use std::path::Path;

use super::LANGUAGE;
use super::scan::{self, Block, Read};
use crate::server::agent::tools::fs::lang::{Ink, Line, Table};

// The suffixes this sorter answers to: a POSIX script, and the two shells that read its language as a superset.
pub(crate) const SUFFIXES: &[&str] = &["sh", "bash", "zsh"];

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let read = scan::read(text);
    let blocks = scan::blocks(&read.code);
    let mut table = Table::new(raw.len(), &LANGUAGE);
    pieces(&raw, &read.code, &blocks, &mut table);
    hats(&raw, &read, &mut table);
    control(&blocks, &mut table);
    table
}

// Every function: the line it opens on, the line its body closes on, and the name it binds.
fn pieces(raw: &[&str], code: &[String], blocks: &[Block], table: &mut Table) {
    for (at, line) in code.iter().enumerate() {
        let Some(name) = head_of(line) else {
            continue;
        };
        // A body written on a later line still belongs to this head; one with no brace at all is the one command after it.
        let Some(open) = opener(code, at) else {
            table.span(at, at, Some(format!("{name} fn")), Some(name));
            continue;
        };
        let close = blocks
            .iter()
            .filter(|block| block.kind == "group" && block.open == open)
            .map(|block| block.close)
            .max()
            .unwrap_or(open);
        let exact = header(raw, at, open);
        table.span(at, close, Some(format!("{name} fn")), Some(exact));
    }
}

// Comment runs: their first and last lines are key, whatever they hold. A line whose code is blank and whose text carries a comment is one; a heredoc's body is a string, not a note.
fn hats(raw: &[&str], read: &Read, table: &mut Table) {
    let n = raw.len();
    let note = |at: usize| {
        read
            .lits
            .iter()
            .any(|lit| lit.line == at && matches!(lit.ink, Ink::Comment))
            && read.code.get(at).is_none_or(|code| code.trim().is_empty())
            && raw.get(at).is_some_and(|line| line.trim_start().starts_with('#'))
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
fn control(blocks: &[Block], table: &mut Table) {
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

// The name a line defines as a function; `None` when the line defines none.
fn head_of(line: &str) -> Option<String> {
    let text = line.trim_start();
    let rest = match text.strip_prefix("function") {
        Some(rest) if rest.starts_with([' ', '\t']) => rest.trim_start(),
        _ => text,
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || "_-.:+@".contains(*c))
        .collect();
    if name.is_empty() {
        return None;
    }
    let tail = rest[name.len()..].trim_start();
    let parens = tail.starts_with("()");
    let keyword = rest.len() < text.len();
    if parens || (keyword && (tail.is_empty() || tail.starts_with('{'))) {
        Some(name)
    } else {
        None
    }
}

// The line the body's brace opens on: this one when it stands here, else the first line of code after the head that opens with one.
fn opener(code: &[String], at: usize) -> Option<usize> {
    if code[at].contains('{') {
        return Some(at);
    }
    let mut line = at + 1;
    while let Some(text) = code.get(line) {
        let text = text.trim();
        if text.is_empty() {
            line += 1;
            continue;
        }
        return text.starts_with('{').then_some(line);
    }
    None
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

// The kind of piece a line opens: a function, in this language's own word for it.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| *word == "fn")
}

// The name a piece binds, read back from the label `shape` was handed.
pub(super) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let name = label.rsplit_once(' ')?.0;
    (!name.is_empty()).then_some(name)
}