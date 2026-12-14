// The SQL sorter: each top-level statement is one piece, and a CREATE/ALTER object is a piece a skeleton draws.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The suffix this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["sql"];

// The kind of object one statement defines, when a skeleton draws its piece.
#[derive(Clone, Copy)]
enum Kind {
    Table,
    View,
    Index,
    Function,
    Procedure,
    Trigger,
    Type,
    Domain,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Table => "table",
            Kind::View => "view",
            Kind::Index => "index",
            Kind::Function => "function",
            Kind::Procedure => "procedure",
            Kind::Trigger => "trigger",
            Kind::Type => "type",
            Kind::Domain => "domain",
        }
    }
}

// What one statement turns out to be.
enum Class {
    // Opens a transaction; the statements up to its commit are one folded block.
    Begin,
    // Closes a transaction.
    End,
    // A CREATE or ALTER of a named object, with the token the object's own keyword sits on.
    Object(Kind, usize),
    // Anything else: a plain statement kept only so grep can fold on it.
    Other,
}

// One piece: its first and last line, the kind it reads by, its own name, and whether a skeleton draws it.
struct Shape {
    open: usize,
    close: usize,
    label: &'static str,
    exact: String,
    drawn: bool,
}

// Every piece of one script, in line order.
fn shapes(text: &str) -> Vec<Shape> {
    let masked = mask(text);
    let starts = line_starts(text);
    let mut out: Vec<Shape> = Vec::new();
    let mut txn: Option<usize> = None;
    for (start, end) in segments(&masked) {
        let toks = tokens(&masked, start, end);
        if toks.is_empty() {
            continue;
        }
        let open = line_of(&starts, start);
        let close = line_of(&starts, end - 1);
        match classify(&masked, &toks) {
            Class::Begin => {
                if txn.is_none() {
                    txn = Some(open);
                }
            }
            Class::End => match txn.take() {
                Some(opened) => out.push(piece(opened, close, "transaction", String::new(), false)),
                None => out.push(piece(open, close, "statement", String::new(), false)),
            },
            Class::Object(kind, at) => {
                if txn.is_none() {
                    let name = object_name(text, &masked, &toks, at);
                    out.push(piece(open, close, kind.label(), name, true));
                }
            }
            Class::Other => {
                if txn.is_none() {
                    out.push(piece(open, close, "statement", String::new(), false));
                }
            }
        }
    }
    if let Some(opened) = txn {
        let close = text.lines().count().max(1);
        out.push(piece(opened, close, "transaction", String::new(), false));
    }
    out
}

fn piece(open: usize, close: usize, label: &'static str, exact: String, drawn: bool) -> Shape {
    Shape {
        open,
        close: close.max(open),
        label,
        exact,
        drawn,
    }
}

// One file's line table.
// The SQL sorter: each statement's two lines are its piece, and a CREATE/ALTER object is the piece a skeleton draws.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let mut out = Table::new(text.lines().count(), &LANGUAGE);
    for shape in shapes(text) {
        let label = Some(shape.label.to_string());
        let exact = (!shape.exact.is_empty()).then_some(shape.exact);
        let open = shape.open - 1;
        let close = shape.close - 1;
        if shape.drawn {
            out.span(open, close, label, exact);
        } else {
            out.veil(open, close, label, exact);
        }
    }
    out
}

// The kind of piece this line opens: `table`, `view`, `transaction`, `statement`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

// The text with every comment, string and dollar-quoted body turned to spaces, newlines kept, so a `;` inside one is no break and a keyword inside one is no word. Double-quoted identifiers stay, since a name is read back off them.
fn mask(text: &str) -> Vec<u8> {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = b.to_vec();
    let mut i = 0;
    while i < n {
        let c = b[i];
        if c == b'-' && b.get(i + 1) == Some(&b'-') {
            while i < n && b[i] != b'\n' {
                out[i] = b' ';
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i = blank_block(b, &mut out, i);
        } else if c == b'\'' {
            i = blank_run(b, &mut out, i, b'\'');
        } else if c == b'$' {
            if let Some((open, width)) = dollar_open(b, i) {
                let delim = &b[open..open + width];
                let end = find_delim(b, open + width, delim).map_or(n, |at| at + width);
                let mut j = i;
                while j < end {
                    if b[j] != b'\n' {
                        out[j] = b' ';
                    }
                    j += 1;
                }
                i = end;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

// Blank a nested block comment, from its `/*` to its matching `*/`; the text's end when it never closes.
fn blank_block(b: &[u8], out: &mut [u8], at: usize) -> usize {
    let n = b.len();
    let mut i = at;
    let mut depth = 0usize;
    while i < n {
        if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            depth += 1;
            out[i] = b' ';
            if i + 1 < n {
                out[i + 1] = b' ';
            }
            i += 2;
        } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
            depth -= 1;
            out[i] = b' ';
            if i + 1 < n {
                out[i + 1] = b' ';
            }
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            if b[i] != b'\n' {
                out[i] = b' ';
            }
            i += 1;
        }
    }
    i
}

// Blank a quoted run opened by `quote`: a doubled quote is an escaped one, and the run may cross lines.
fn blank_run(b: &[u8], out: &mut [u8], at: usize, quote: u8) -> usize {
    let n = b.len();
    let mut i = at;
    out[i] = b' ';
    i += 1;
    while i < n {
        if b[i] == quote {
            if b.get(i + 1) == Some(&quote) {
                out[i] = b' ';
                out[i + 1] = b' ';
                i += 2;
                continue;
            }
            out[i] = b' ';
            return i + 1;
        }
        if b[i] != b'\n' {
            out[i] = b' ';
        }
        i += 1;
    }
    i
}

// The width of a dollar delimiter opening at `at`: `$$` or `$tag$`; none for a `$1` placeholder or a lone `$`.
fn dollar_open(b: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut j = at + 1;
    if b.get(j) == Some(&b'$') {
        return Some((at, 2));
    }
    if j < b.len() && (b[j].is_ascii_alphabetic() || b[j] == b'_') {
        j += 1;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
            j += 1;
        }
        if b.get(j) == Some(&b'$') {
            return Some((at, j + 1 - at));
        }
    }
    None
}

// Where `delim` next stands at or after `from`.
fn find_delim(b: &[u8], from: usize, delim: &[u8]) -> Option<usize> {
    let width = delim.len();
    let mut at = from;
    while at + width <= b.len() {
        if &b[at..at + width] == delim {
            return Some(at);
        }
        at += 1;
    }
    None
}

// The byte ranges of every statement, split at each `;` and trimmed of surrounding space.
fn segments(masked: &[u8]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    for (i, &byte) in masked.iter().enumerate() {
        if byte == b';' {
            push_trimmed(&mut out, masked, start, i);
            start = i + 1;
        }
    }
    push_trimmed(&mut out, masked, start, masked.len());
    out
}

fn push_trimmed(out: &mut Vec<(usize, usize)>, masked: &[u8], start: usize, end: usize) {
    let mut a = start;
    while a < end && masked[a].is_ascii_whitespace() {
        a += 1;
    }
    let mut b = end;
    while b > a && masked[b - 1].is_ascii_whitespace() {
        b -= 1;
    }
    if a < b {
        out.push((a, b));
    }
}

// The whitespace-separated tokens inside one statement, as byte ranges.
fn tokens(masked: &[u8], start: usize, end: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut i = start;
    while i < end {
        while i < end && masked[i].is_ascii_whitespace() {
            i += 1;
        }
        let a = i;
        while i < end && !masked[i].is_ascii_whitespace() {
            i += 1;
        }
        if a < i {
            out.push((a, i));
        }
    }
    out
}

// One token, lowercased.
fn lower(masked: &[u8], token: (usize, usize)) -> String {
    String::from_utf8_lossy(&masked[token.0..token.1]).to_ascii_lowercase()
}

// What one statement is, read off its leading words.
fn classify(masked: &[u8], toks: &[(usize, usize)]) -> Class {
    match lower(masked, toks[0]).as_str() {
        "begin" => Class::Begin,
        "start" => {
            if toks.len() > 1 && lower(masked, toks[1]) == "transaction" {
                Class::Begin
            } else {
                Class::Other
            }
        }
        "commit" | "rollback" | "end" => Class::End,
        "alter" => {
            if toks.len() > 1 && lower(masked, toks[1]) == "table" {
                Class::Object(Kind::Table, 1)
            } else {
                Class::Other
            }
        }
        "create" => create(masked, toks),
        _ => Class::Other,
    }
}

// The object a CREATE statement defines, skipping its modifiers; a CREATE of anything unlisted is a plain statement.
fn create(masked: &[u8], toks: &[(usize, usize)]) -> Class {
    let mut i = 1;
    while i < toks.len() {
        let kind = match lower(masked, toks[i]).as_str() {
            "table" => Some(Kind::Table),
            "view" => Some(Kind::View),
            "index" => Some(Kind::Index),
            "function" => Some(Kind::Function),
            "procedure" => Some(Kind::Procedure),
            "trigger" => Some(Kind::Trigger),
            "type" => Some(Kind::Type),
            "domain" => Some(Kind::Domain),
            "or" | "replace" | "temp" | "temporary" | "global" | "local" | "unique"
            | "materialized" | "unlogged" | "recursive" => None,
            _ => return Class::Other,
        };
        if let Some(kind) = kind {
            return Class::Object(kind, i);
        }
        i += 1;
    }
    Class::Other
}

// The name a CREATE/ALTER object carries: the token after its keyword, past `IF [NOT] EXISTS`, quotes and a name's open paren cut away.
fn object_name(text: &str, masked: &[u8], toks: &[(usize, usize)], keyword: usize) -> String {
    let mut j = keyword + 1;
    while j < toks.len() {
        let word = lower(masked, toks[j]);
        if matches!(
            word.as_str(),
            "if" | "not" | "exists" | "concurrently" | "on"
        ) {
            j += 1;
            continue;
        }
        break;
    }
    let Some(token) = toks.get(j) else {
        return String::new();
    };
    let name = text[token.0..token.1].trim().trim_matches('"');
    name.split('(').next().unwrap_or(name).trim().to_string()
}

// The byte index each line starts at.
fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::with_capacity(text.lines().count() + 1);
    starts.push(0);
    for (at, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(at + 1);
        }
    }
    starts
}

// The 1-based line a byte stands on.
fn line_of(starts: &[usize], byte: usize) -> usize {
    starts.partition_point(|start| *start <= byte).max(1)
}
