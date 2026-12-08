// The TypeScript sorter: which lines are key, what each piece is, and where its brace body ends.

use crate::server::agent::tools::fs::lang::{Line, Table};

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
fn braces(read: &Read) -> Vec<Pair> {
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<Pair> = Vec::new();
    for line in 0..read.len() {
        for (at, ch) in read.at(line).chars().enumerate() {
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
fn depths(read: &Read) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::with_capacity(read.len());
    let mut depth = 0i32;
    for line in 0..read.len() {
        out.push(depth);
        for ch in read.at(line).chars() {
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

// The `{` that opens a head's body: the outermost brace pair the head's own statement holds, so a type literal inside its parentheses or its return type is no body.
fn body_brace(pairs: &[Pair], at: usize, end: usize) -> Option<(usize, usize)> {
    pairs
        .iter()
        .filter(|pair| pair.open >= at && pair.close <= end)
        .max_by_key(|pair| pair.close)
        .map(|pair| (pair.open, pair.at))
}

// The characters a line may end with while its statement still wants the line below: a value half written, a list still open.
const CARRIED: &[char] = &['=', '+', '-', '*', '/', '<', ',', ':', '?'];

// The characters a line may open with while it belongs to the statement above: an operator a written-out value carries over, the dot a chain hangs on, and the brace a head writes on a line of its own.
const LED: &[char] = &['|', '&', '.', '?', ':', '=', '>', '{'];

// The line a statement ends on: the line its own brackets close on and its own value finishes on, never the declaration written below it.
fn statement_end(read: &Read, at: usize) -> usize {
    let mut depth = 0i32;
    let mut end = at;
    for line in at..read.len() {
        for ch in read.at(line).chars() {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        let raw = read.raw_at(line).trim();
        // A blank line and a comment of its own belong to the statement they stand in.
        if raw.is_empty() || read.noted(line) {
            continue;
        }
        end = line;
        if depth > 0 {
            continue;
        }
        // A statement is over when nothing it left open wants the line below: no half-written value, no operator, no `from` to come.
        if raw.ends_with(';') || !(carried(raw) || leads(read, line + 1)) {
            return line;
        }
    }
    end
}

// Whether this line leaves its statement unfinished: a value half written, a member list still open, or the word a specifier follows.
fn carried(raw: &str) -> bool {
    raw.ends_with("=>") || raw.ends_with("from") || raw.ends_with(CARRIED)
}

// The first line below `from` that carries anything but a comment.
fn next_code(read: &Read, from: usize) -> Option<usize> {
    (from..read.len()).find(|at| {
        let raw = read.raw_at(*at).trim();
        !raw.is_empty() && !read.noted(*at)
    })
}

// Whether the line below belongs to the statement above it: a written-out value carries an operator over, a chain carries its dot, and a specifier carries the `from` its module is named on.
fn leads(read: &Read, line: usize) -> bool {
    next_code(read, line).is_some_and(|at| {
        let raw = read.raw_at(at).trim_start();
        raw.starts_with(LED) || strip_word(raw, "from").is_some()
    })
}

// One piece's own header, folded over the lines it continues onto.
fn header(read: &Read, head: usize, end: usize) -> String {
    let mut text = String::new();
    for line in head..=end {
        let line = read.raw_at(line).trim();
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

    let mut depth = 0i32;
    let mut chars = head.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth <= 0 => return false,
            '=' if depth <= 0 && chars.peek() == Some(&'>') => return true,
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

// The kind and name a line opens as a piece; `None` when the line opens none. A specifier names its module from the file's own text, since the scan blanks every string.
fn head_of(code: &str, raw: &str) -> Option<(&'static str, String)> {
    let text = code.trim_start();
    if strip_word(text, "import").is_some() {
        return Some(("import", specifier(raw)));
    }
    let mut body = text;
    if let Some(rest) = strip_word(text, "export") {
        let rest = rest.trim_start();
        let plain = strip_word(rest, "type").map_or(rest, str::trim_start);
        if plain.starts_with('*') || plain.starts_with('{') {
            return Some(("export", specifier(raw)));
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
fn one(read: &Read, pairs: &[Pair], table: &mut Table, at: usize) {
    let Some((kind, name)) = head_of(read.at(at), read.raw_at(at)) else {
        return;
    };
    let label = Some(if name.is_empty() {
        kind.to_string()
    } else {
        format!("{name} {kind}")
    });
    let end = statement_end(read, at);
    // A specifier and a type alias are one statement: their own lines carry the whole of what they say.
    if matches!(kind, "import" | "export" | "type") {
        table.span(at, end, label, Some(header(read, at, end)));
        return;
    }
    match body_brace(pairs, at, end) {
        Some((open, col)) => match close_at(pairs, open, col) {
            Some(close) if close > at => table.span(at, close, label, Some(header(read, at, open))),
            _ => table.span(at, end, label, Some(header(read, at, end))),
        },
        None => table.span(at, end, label, Some(header(read, at, end))),
    }
}

// The pieces of one file: its own declarations, and those a namespace body declares.
pub(super) fn pieces(read: &Read, table: &mut Table) {
    let depth = depths(read);
    let pairs = braces(read);
    for at in 0..read.len() {
        if depth[at] == 0 {
            one(read, &pairs, table, at);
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
                one(read, &pairs, table, at);
            }
        }
    }
}

// Comment runs: their first and last lines are key, whatever they hold. A line whose code is blank and whose text carries a comment is one.
pub(super) fn hats(read: &Read, table: &mut Table) {
    let n = read.len();
    let mut at = 0;

    while at < n {
        if !read.noted(at) {
            at += 1;
            continue;
        }
        let start = at;
        let mut end = at;
        let mut probe = at + 1;

        while probe < n && read.noted(probe) {
            end = probe;
            probe += 1;
        }
        // A run that owns nothing is a note to the reader and gets no number, except at the file's own head, which a change can name.
        if start == 0 || (end + 1 < n && !read.raw_at(end + 1).trim().is_empty()) {
            table.span(start, end, None, None);
        }
        at = end + 1;
    }
}

// The member a class body line declares: a method, or a field whose value is a function; `None` for a field and anything else.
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
    if tail.starts_with('(') || tail.starts_with('<') {
        return Some(("method", name));
    }
    let value = assignment(tail)?;
    is_function(&value).then_some(("fn", name))
}

// The members a class or interface body declares, one piece each.
pub(super) fn members(read: &Read, table: &mut Table) {
    let depth = depths(read);
    let pairs = braces(read);
    let owners: Vec<(usize, usize)> = table
        .pieces()
        .into_iter()
        .filter(|(_, line)| matches!(shape(line), Some("class" | "interface")))
        .filter_map(|(at, _)| table.end(at).map(|end| (at, end)))
        .collect();

    for (head, close) in owners {
        let body = depth.get(head).copied().unwrap_or(0) + 1;

        for at in head + 1..close {
            if depth.get(at).copied() != Some(body) || table.key(at) {
                continue;
            }
            let Some((kind, name)) = member(read.at(at)) else {
                continue;
            };
            let label = Some(format!("{name} {kind}"));

            let end = statement_end(read, at);
            match body_brace(&pairs, at, end).and_then(|(open, col)| {
                close_at(&pairs, open, col)
                    .filter(|last| *last < close)
                    .map(|end| (open, end))
            }) {
                Some((open, end)) if end > at => {
                    table.span(at, end, label, Some(header(read, at, open)));
                }
                _ => table.span(at, end, label, Some(header(read, at, end))),
            }
        }
    }
}

// A long function's own blocks: the branches, loops and groups of its body.
pub(super) fn control(read: &Read, table: &mut Table) {
    let pairs = braces(read);
    let long: Vec<(usize, usize)> = table
        .pieces()
        .into_iter()
        .filter(|(_, line)| matches!(shape(line), Some("fn" | "method")))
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
