// The shell sorter: which lines are key, what each piece is, and where its body ends.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Ink, Line, Table};

use super::{Code, Read, read};

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let read = read(text);
    let blocks = blocks(&read.code);
    let mut table = Table::new(raw.len(), &super::super::LANGUAGE);
    pieces(&raw, &read.code, &blocks, &mut table);
    hats(&raw, &read, &mut table);
    control(&blocks, &mut table);
    table
}

// The kind of piece a line opens: a function, in this language's own word for it.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| *word == "fn")
}

// The name a piece binds, read back from the label `shape` was handed.
pub(crate) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let name = label.rsplit_once(' ')?.0;
    (!name.is_empty()).then_some(name)
}

// One block of a file: the word that opened it, the line it opened on, and the line that closed it.
#[derive(Clone, Copy)]
pub(super) struct Block {
    // `if`, `for`, `while`, `until`, `select`, `case`, or `group` for a bare `{`.
    pub(super) kind: &'static str,
    pub(super) open: usize,
    pub(super) close: usize,
}

// Every block a text opens, in the order it closes. A block the text never closed ends on its own opening line.
pub(super) fn blocks(code: &Code) -> Vec<Block> {
    let mut stack: Vec<Block> = Vec::new();
    let mut out: Vec<Block> = Vec::new();
    for at in 0..code.len() {
        // Whether the next word stands where a command would: only there may a word open or close a block.
        let mut head = true;
        for word in tokens(code.at(at)) {
            if let Some(kind) = head.then(|| opener(word)).flatten() {
                stack.push(Block {
                    kind,
                    open: at,
                    close: at,
                });
                continue;
            }
            if let Some(kinds) = head.then(|| closer(word)).flatten() {
                close(&mut stack, &mut out, kinds, at);
                head = true;
                continue;
            }
            match word {
                "{" if head => {
                    stack.push(Block {
                        kind: "group",
                        open: at,
                        close: at,
                    });
                }
                "}" if head => close(&mut stack, &mut out, &["group"], at),
                ")" | ";" | "|" | "&" => head = true,
                "(" => {}
                _ => head = keeps(word),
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

// One line as words: the separators standing alone, everything else a word of its own. A brace belongs to the word it touches, so `${x}` and `{a,b}` open no block.
fn tokens(line: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let mut start: Option<usize> = None;
    for (at, ch) in line.char_indices() {
        let alone = ";|&()".contains(ch) || ("{}".contains(ch) && start.is_none());
        if !alone && !ch.is_whitespace() {
            if start.is_none() {
                start = Some(at);
            }
            continue;
        }
        if let Some(from) = start.take() {
            out.push(&line[from..at]);
        }
        if !ch.is_whitespace() {
            out.push(&line[at..at + ch.len_utf8()]);
        }
    }
    if let Some(from) = start {
        out.push(&line[from..]);
    }
    out
}

// The block a word opens, when it opens one.
fn opener(word: &str) -> Option<&'static str> {
    match word {
        "if" => Some("if"),
        "for" => Some("for"),
        "while" => Some("while"),
        "until" => Some("until"),
        "select" => Some("select"),
        "case" => Some("case"),
        _ => None,
    }
}

// The blocks a closing word ends.
fn closer(word: &str) -> Option<&'static [&'static str]> {
    match word {
        "fi" => Some(&["if"]),
        "done" => Some(&["for", "while", "until", "select"]),
        "esac" => Some(&["case"]),
        _ => None,
    }
}

// End the nearest block of one of these kinds, with every block opened inside it.
fn close(stack: &mut Vec<Block>, out: &mut Vec<Block>, kinds: &[&str], at: usize) {
    let Some(seat) = stack.iter().rposition(|held| kinds.contains(&held.kind)) else {
        return;
    };
    let mut held = stack.split_off(seat);
    let mut done = held.remove(0);
    done.close = at;
    out.push(done);
}

// Whether the word leaves the line at a command's head, so the word after it is read as one.
fn keeps(word: &str) -> bool {
    matches!(word, "then" | "do" | "else" | "elif" | "in" | "!" | "time")
}

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// Every function: the line it opens on, the line its body closes on, and the name it binds.
pub(super) fn pieces(raw: &[&str], code: &Code, blocks: &[Block], table: &mut Table) {
    for at in 0..code.len() {
        let Some(name) = head_of(code.at(at)) else {
            continue;
        };
        // A body written on a later line still belongs to this head; one with no brace at all is the one command after it.
        let Some(open) = brace_at(code, at) else {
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
pub(super) fn hats(raw: &[&str], read: &Read, table: &mut Table) {
    let n = raw.len();
    let note = |at: usize| {
        read.lit_slice(at)
            .iter()
            .any(|lit| matches!(lit.ink, Ink::Comment))
            && read.code.at(at).trim().is_empty()
            && raw
                .get(at)
                .is_some_and(|line| line.trim_start().starts_with('#'))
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
fn brace_at(code: &Code, at: usize) -> Option<usize> {
    if code.at(at).contains('{') {
        return Some(at);
    }
    let mut line = at + 1;
    while line < code.len() {
        let text = code.at(line).trim();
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
