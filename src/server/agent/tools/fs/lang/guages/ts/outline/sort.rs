// The TypeScript sorter: which lines are key, what each piece is, and where its brace body ends.

use crate::server::agent::tools::fs::lang::{Ink, Line, Table};

use super::Read;

// The kinds a label may end with, in this language's own words.
const KINDS: &[&str] = &[
    "fn",
    "class",
    "interface",
    "type",
    "enum",
    "namespace",
    "import",
    "export",
    "method",
    "const",
];

// A function at least this long hands out key lines inside its body.
const LONG: usize = 15;

// A head's own statement is read within this many lines of its start.
const NEAR: usize = 64;

// The head words that may stand before a declaration's own word.
const LEADERS: &[&str] = &["default", "declare", "abstract", "async"];

// The modifiers a class member may carry before its own name.
const MODIFIERS: &[&str] = &[
    "public",
    "private",
    "protected",
    "readonly",
    "static",
    "abstract",
    "override",
    "async",
    "declare",
    "accessor",
    "get",
    "set",
];

// One brace pair: the line and char its opener sits at, and the line its closer ends on.
#[derive(Clone, Copy)]
struct Pair {
    open: usize,
    at: usize,
    close: usize,
}

// Every matched `{` … `}` in one text.
fn braces(code: &[String]) -> Vec<Pair> {
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<Pair> = Vec::new();
    for (line, text) in code.iter().enumerate() {
        for (at, ch) in text.chars().enumerate() {
            match ch {
                '{' => stack.push((line, at)),
                '}' => {
                    if let Some((open, at)) = stack.pop() {
                        out.push(Pair {
                            open,
                            at,
                            close: line,
                        });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

// The brace depth of every line, counted before that line's own braces open.
fn depths(code: &[String]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::with_capacity(code.len());
    let mut depth = 0i32;
    for line in code {
        out.push(depth);
        for ch in line.chars() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
    }
    out
}

// The closer line of the brace opened at one position.
fn close_at(pairs: &[Pair], line: usize, at: usize) -> Option<usize> {
    pairs
        .iter()
        .find(|pair| pair.open == line && pair.at == at)
        .map(|pair| pair.close)
}

// The `{` that opens a head's body: the first one standing outside any bracket, before the head's own statement ends. A type literal inside parentheses is no body.
fn body_brace(code: &[String], head: usize) -> Option<(usize, usize)> {
    let mut depth = 0i32;
    for line in head..code.len().min(head + NEAR) {
        for (at, ch) in code[line].chars().enumerate() {
            match ch {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                '{' if depth <= 0 => return Some((line, at)),
                ';' if depth <= 0 => return None,
                _ => {}
            }
        }
    }
    None
}

// The line a statement opens on and the line it ends on, folded from a head.
fn statement_end(code: &[String], at: usize) -> usize {
    let mut depth = 0i32;
    for line in at..code.len().min(at + NEAR) {
        for ch in code[line].chars() {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        let text = code[line].trim_end();
        if depth <= 0 && (text.ends_with(';') || (line > at && !continues(text))) {
            return line;
        }
    }
    at
}

// Whether a line of code carries its statement onto the next line.
fn continues(text: &str) -> bool {
    text.is_empty()
        || text.ends_with([
            '=', '|', '&', ',', '(', '<', '+', '-', '*', '/', ':', '?', '>',
        ])
        || text.ends_with("from")
        || text.starts_with(['|', '&'])
}

// One piece's own header, folded over the lines it continues onto.
fn header(raw: &[String], head: usize, end: usize) -> String {
    let mut text = String::new();
    for line in raw.iter().take(end + 1).skip(head) {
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
    ["{}", "{"]
        .iter()
        .find_map(|tail| text.strip_suffix(tail))
        .unwrap_or(text)
        .trim_end()
        .to_string()
}

// The text after one leading keyword, when the keyword stands whole at the head of the line.
fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    rest.starts_with([' ', '\t', '(', '{', '*', '<', '['])
        .then_some(rest)
}

// One identifier at the head of a text, and the text after it.
fn ident_after(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let name: String = text
        .chars()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$'))
        .collect();
    (!name.is_empty()).then(|| (name.clone(), &text[name.len()..]))
}

// The value side of a binding: the text after the first `=` that is not part of an arrow, at the binding's own depth.
fn assignment(tail: &str) -> Option<String> {
    let mut depth = 0i32;
    let mut rest = tail.chars().peekable();
    while let Some(ch) = rest.next() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth <= 0 => return None,
            '=' if depth <= 0 && rest.peek() != Some(&'>') => return Some(rest.collect()),
            _ => {}
        }
    }
    None
}

// Whether a binding's value is a function: `() => …`, or a `function` expression.
fn is_function(value: &str) -> bool {
    let head = value.trim_start();
    if head.starts_with("function") || head.starts_with("async function") {
        return true;
    }
    let chars: Vec<char> = head.chars().collect();
    let mut depth = 0i32;
    for at in 0..chars.len() {
        match chars[at] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth <= 0 => return false,
            '=' if depth <= 0 && chars.get(at + 1) == Some(&'>') => return true,
            _ => {}
        }
    }
    false
}

// What a `const`, `let` or `var` binds: a function when its value is one, a value otherwise.
fn binding(rest: &str) -> Option<(&'static str, String)> {
    let (name, tail) = ident_after(rest)?;
    let value = assignment(tail)?;
    Some((if is_function(&value) { "fn" } else { "const" }, name))
}

// The module a specifier line names, as written; empty when the line names none.
fn specifier(text: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    for ch in text.chars() {
        match quote {
            Some(close) if ch == close => return out,
            Some(_) => out.push(ch),
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            _ => {}
        }
    }
    String::new()
}

// The text after the head words that may precede a declaration.
fn leaders(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        let Some(rest) = LEADERS.iter().find_map(|word| strip_word(text, word)) else {
            return text;
        };
        text = rest;
    }
}

// The kind and name a line opens as a piece; `None` when the line opens none.
fn head_of(code: &str) -> Option<(&'static str, String)> {
    let text = code.trim_start();
    if strip_word(text, "import").is_some() {
        return Some(("import", specifier(text)));
    }
    let mut body = text;
    if let Some(rest) = strip_word(text, "export") {
        let rest = rest.trim_start();
        let plain = strip_word(rest, "type").map_or(rest, str::trim_start);
        if plain.starts_with('*') || plain.starts_with('{') {
            return Some(("export", specifier(plain)));
        }
        body = rest;
    }
    let text = leaders(body);
    for (word, kind) in [
        ("function", "fn"),
        ("class", "class"),
        ("interface", "interface"),
        ("enum", "enum"),
        ("namespace", "namespace"),
        ("module", "namespace"),
    ] {
        if let Some(rest) = strip_word(text, word) {
            let rest = rest.trim_start().trim_start_matches('*').trim_start();
            let name = ident_after(rest).map_or_else(|| "anon".to_string(), |(name, _)| name);
            return Some((kind, name));
        }
    }
    if let Some(rest) = strip_word(text, "type") {
        let (name, _) = ident_after(rest)?;
        return Some(("type", name));
    }
    for word in ["const", "let", "var"] {
        let Some(rest) = strip_word(text, word) else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(rest) = strip_word(rest, "enum") {
            let (name, _) = ident_after(rest)?;
            return Some(("enum", name));
        }
        return binding(rest);
    }
    None
}

// One declaration's piece: its span and its own text.
fn one(raw: &[String], code: &[String], pairs: &[Pair], table: &mut Table, at: usize) {
    let Some((kind, name)) = head_of(&code[at]) else {
        return;
    };
    let label = Some(if name.is_empty() {
        kind.to_string()
    } else {
        format!("{name} {kind}")
    });
    // A specifier and a type alias are one statement, and their own line carries the whole of what they say.
    if matches!(kind, "import" | "export" | "type") {
        let end = statement_end(code, at);
        table.span(at, end, label, Some(header(raw, at, end)));
        return;
    }
    let Some((open, col)) = body_brace(code, at) else {
        let end = statement_end(code, at);
        table.span(at, end, label, Some(header(raw, at, end)));
        return;
    };
    match close_at(pairs, open, col) {
        Some(close) if close > at => table.span(at, close, label, Some(header(raw, at, open))),
        _ => table.span(at, at, label, Some(header(raw, at, at))),
    }
}

// The pieces of one file: its own declarations, and those a namespace body declares.
pub(super) fn pieces(raw: &[String], code: &[String], table: &mut Table) {
    let depth = depths(code);
    let pairs = braces(code);
    for at in 0..code.len() {
        if depth[at] == 0 {
            one(raw, code, &pairs, table, at);
        }
    }
    let bodies: Vec<(usize, usize)> = table
        .pieces()
        .into_iter()
        .filter(|(_, line)| shape(line) == Some("namespace"))
        .filter_map(|(at, _)| table.end(at).map(|end| (at, end)))
        .collect();
    for (head, close) in bodies {
        let body = depth.get(head).copied().unwrap_or(0) + 1;
        for at in head + 1..close {
            if depth.get(at).copied() == Some(body) {
                one(raw, code, &pairs, table, at);
            }
        }
    }
}

// Comment runs: their first and last lines are key, whatever they hold. A line whose code is blank and whose text carries a comment is one.
pub(super) fn hats(read: &Read, table: &mut Table) {
    let n = read.raw.len();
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
        // A run that owns nothing is a note to the reader and gets no number, except at the file's own head, which a change can name.
        if start == 0 || (end + 1 < n && !read.raw[end + 1].trim().is_empty()) {
            table.span(start, end, None, None);
        }
        at = end + 1;
    }
}

// The method a class body line declares; `None` for a field and anything else.
fn member(line: &str) -> Option<(&'static str, String)> {
    let mut text = line.trim_start();
    loop {
        let Some(rest) = MODIFIERS.iter().find_map(|word| strip_word(text, word)) else {
            break;
        };
        text = rest.trim_start();
    }
    let text = text.trim_start().trim_start_matches('#');
    let (name, tail) = ident_after(text)?;
    let tail = tail.trim_start();
    (tail.starts_with('(') || tail.starts_with('<')).then_some(("method", name))
}

// The members a class body declares, one piece each.
pub(super) fn members(raw: &[String], code: &[String], table: &mut Table) {
    let depth = depths(code);
    let pairs = braces(code);
    let classes: Vec<(usize, usize)> = table
        .pieces()
        .into_iter()
        .filter(|(_, line)| shape(line) == Some("class"))
        .filter_map(|(at, _)| table.end(at).map(|end| (at, end)))
        .collect();
    for (head, close) in classes {
        let body = depth.get(head).copied().unwrap_or(0) + 1;
        for at in head + 1..close {
            if depth.get(at).copied() != Some(body) || table.key(at) {
                continue;
            }
            let Some((kind, name)) = member(&code[at]) else {
                continue;
            };
            let label = Some(format!("{name} {kind}"));
            let body = body_brace(code, at).and_then(|(open, col)| {
                close_at(&pairs, open, col)
                    .filter(|last| *last < close)
                    .map(|end| (open, end))
            });
            match body {
                Some((open, end)) if end > at => {
                    table.span(at, end, label, Some(header(raw, at, open)));
                }
                _ => table.span(at, at, label, Some(header(raw, at, at))),
            }
        }
    }
}

// A long function's own blocks: the branches, loops and groups of its body.
pub(super) fn control(code: &[String], table: &mut Table) {
    let pairs = braces(code);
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
        for pair in &pairs {
            if pair.open <= head || pair.close >= close || table.key(pair.open) {
                continue;
            }
            table.span(pair.open, pair.close.min(close), None, None);
        }
    }
}

// The kind of piece a line opens, in this language's own words.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let kind = label.rsplit_once(' ').map_or(label, |(_, kind)| kind);
    KINDS.contains(&kind).then_some(kind)
}
