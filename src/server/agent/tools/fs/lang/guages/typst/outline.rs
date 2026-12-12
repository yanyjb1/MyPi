// The Typst sorter: headings and their reach, fenced blocks, script declarations and lists, each a piece a model navigates by.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// The suffix this sorter answers to.
pub(crate) const SUFFIXES: &[&str] = &["typ"];

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let mut out = Table::new(raw.len(), &LANGUAGE);
    let mut headings: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < raw.len() {
        if let Some(run) = opens(raw[at]) {
            at = fenced(&raw, &mut out, at, run);
        } else if let Some(level) = heading(raw[at]) {
            headings.push((at, level));
            at += 1;
        } else if let Some(exact) = script(raw[at]) {
            out.span(at, at, Some("script".to_string()), Some(exact));
            at += 1;
        } else if marker(raw[at]) {
            at = listed(&raw, &mut out, at);
        } else {
            at += 1;
        }
    }
    sections(&raw, &mut out, &headings);
    out
}

// The kind of piece this line opens: `heading`, `fence`, `script`, `list`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

// The run of backticks this line opens a fence with, when it opens one: three or more, leading the line.
pub(super) fn opens(line: &str) -> Option<usize> {
    let text = line.trim_start();
    let run = text.chars().take_while(|one| *one == '`').count();
    (run >= 3).then_some(run)
}

// Whether this line is only a run of at least `run` backticks, which is the fence closing.
pub(super) fn closes(line: &str, run: usize) -> bool {
    let text = line.trim();
    let marks = text.chars().take_while(|one| *one == '`').count();
    marks >= run && marks == text.chars().count()
}

// The word a fence names itself with, after its opening run: ```` ```rust ```` reads `rust`.
pub(super) fn info(line: &str, run: usize) -> Option<String> {
    let text = line.trim();
    let rest: String = text.chars().skip(run).collect();
    let rest = rest.trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

// A fenced block: its two fence lines are key, and nothing inside is read as structure.
fn fenced(raw: &[&str], table: &mut Table, open: usize, run: usize) -> usize {
    let name = info(raw[open], run);
    if let Some(close) = (open + 1..raw.len()).find(|at| closes(raw[*at], run)) {
        table.veil(open, close, Some("fence".to_string()), name);
        close + 1
    } else {
        table.veil(open, open, Some("fence".to_string()), name);
        open + 1
    }
}

// A heading's level, when this line is one: one or more `=`, then a space or the line's end.
pub(super) fn heading(line: &str) -> Option<usize> {
    let text = line.trim_start();
    let level = text.chars().take_while(|one| *one == '=').count();
    if level == 0 {
        return None;
    }
    let rest = &text[level..];
    (rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t')).then_some(level)
}

// The top-level script a line declares, when it opens one: a `#let`, `#set`, `#show`, `#import` or `#include`, kept as its own piece.
fn script(line: &str) -> Option<String> {
    let text = line.trim();
    if ["#let", "#set", "#show", "#import", "#include"]
        .iter()
        .any(|head| opens_with(text, head))
    {
        Some(clip(text))
    } else {
        None
    }
}

// Whether one text begins with `head` and that head then ends at a word boundary, so `#letx` is no `#let`.
fn opens_with(text: &str, head: &str) -> bool {
    let Some(rest) = text.strip_prefix(head) else {
        return false;
    };
    let next = rest.chars().next();
    next.is_none() || matches!(next, Some(' ' | '\t' | ':' | '(' | '[' | '"'))
}

// The name a `#let` binds, when it binds a plain one: the word after `#let`, or none for a destructuring pattern.
pub(super) fn let_name(line: &str) -> Option<String> {
    let text = line.trim();
    let rest = text.strip_prefix("#let")?;
    let next = rest.chars().next();
    if !(next.is_none() || matches!(next, Some(' ' | '\t' | ':' | '(' | '[' | '"'))) {
        return None;
    }
    let rest = rest.trim_start();
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    (!name.is_empty()).then_some(name)
}

// Whether this line starts a list item: `-`, `+`, or a `/` term, each then a space.
pub(super) fn marker(line: &str) -> bool {
    let text = line.trim_start();
    let mut chars = text.chars();
    match chars.next() {
        Some('-' | '+' | '/') => matches!(chars.next(), Some(' ' | '\t')),
        _ => false,
    }
}

// One list: its first and its last line are key, and the run ends where the indentation falls back below its first item.
fn listed(raw: &[&str], table: &mut Table, open: usize) -> usize {
    let base = indent(raw[open]);
    let mut at = open;
    let mut last = open;
    while at < raw.len() {
        let line = raw[at];
        if line.trim().is_empty() {
            at += 1;
            continue;
        }
        if !marker(line) || indent(line) < base {
            break;
        }
        last = at;
        at += 1;
    }
    let first = raw[open].trim().to_string();
    table.veil(open, last, Some("list".to_string()), Some(first));
    at
}

// How far this line is indented: a list's nesting is its indentation and nothing else.
fn indent(line: &str) -> usize {
    line.chars()
        .take_while(|one| *one == ' ' || *one == '\t')
        .count()
}

// Every heading's section: its line is key, its reach runs to the next heading no deeper than it, so a model folds a document by its outline.
fn sections(raw: &[&str], table: &mut Table, headings: &[(usize, usize)]) {
    let last = raw.len().saturating_sub(1);
    for (index, (at, level)) in headings.iter().enumerate() {
        let end = headings[index + 1..]
            .iter()
            .find(|(_, deeper)| deeper <= level)
            .map_or(last, |(next, _)| next.saturating_sub(1));
        let end = trail(raw, *at, end);
        let exact = raw[*at].trim().to_string();
        table.reach(*at, end, Some("heading".to_string()), Some(exact));
    }
}

// The last line of a range that carries something: trailing blank lines belong to no section.
fn trail(raw: &[&str], from: usize, end: usize) -> usize {
    let mut end = end.min(raw.len().saturating_sub(1));
    while end > from && raw[end].trim().is_empty() {
        end -= 1;
    }
    end
}

// One piece's own name, kept short enough to print on a skeleton line.
fn clip(text: &str) -> String {
    const MAX: usize = 200;
    let text = text.trim();
    text.chars().take(MAX).collect()
}
