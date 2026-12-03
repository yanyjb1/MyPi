// The shell language's own staining: comments, quotes, heredoc bodies, variables, keywords, calls and marks.

use std::path::Path;

use super::outline::{self, Lit};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words the shell reserves. A builtin is a command like any other, and paints as one.
const KEYWORDS: &[&str] = &[
    "case", "coproc", "do", "done", "elif", "else", "esac", "fi", "for", "function", "if", "in",
    "select", "then", "time", "until", "while",
];

// The words that put the next word back where a command would stand.
const HEADS: &[&str] = &["do", "elif", "else", "if", "then", "time", "until", "while"];

// What the next word of a line stands in: where a command would, a case's pattern list, or neither.
#[derive(Clone, Copy)]
struct Mood {
    // Whether the next word stands where a command would.
    head: bool,
    // How many `case` bodies are open.
    cases: usize,
    // Whether the open one at hand is still reading its patterns.
    pattern: bool,
}

impl Mood {
    // What one reserved word leaves behind it. `function` stays a head, because the name it binds paints as a command's own.
    fn word(&mut self, word: &str) {
        self.head = HEADS.contains(&word) || word == "function";
        match word {
            "case" => {
                self.cases += 1;
                self.pattern = false;
            }
            "in" if self.cases > 0 => self.pattern = true,
            "esac" => {
                self.cases = self.cases.saturating_sub(1);
                self.pattern = false;
            }
            _ => {}
        }
    }
}

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let read = outline::read(text);
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<Stained> = Vec::new();
    let mut mood = Mood {
        head: true,
        cases: 0,
        pattern: false,
    };
    for at in 0..read.code.len() {
        let Some(text) = raw.get(at) else {
            continue;
        };
        // A newline ends the statement, so a new line's first word stands where a command would.
        mood.head = true;
        let mut marks = words(read.code.at(at), read.lit_slice(at), &mut mood);
        marks.extend(
            read.lit_slice(at)
                .iter()
                .map(|lit| (lit.from, lit.to, lit.ink)),
        );
        marks.sort_by_key(|(from, _, _)| *from);
        out.extend(frames(at + 1, text, marks));
    }
    for sub in &read.subs {
        let base = {
            let line = raw.get(sub.line).copied().unwrap_or("");
            col_at(line, sub.col)
        };
        for stain in scan(&sub.body, _path) {
            let line = sub.line + stain.line;
            let (from, to) = if stain.line == 1 {
                (base + stain.from, base + stain.to)
            } else {
                (stain.from, stain.to)
            };
            out.push(Stained {
                line,
                from,
                to,
                ink: stain.ink,
            });
        }
    }
    out
}

// The literal segment covering a char index, and where it ends.
fn lit_to(lits: &[Lit], i: usize) -> Option<usize> {
    lits.iter()
        .find(|lit| lit.from <= i && i < lit.to)
        .map(|lit| lit.to)
}

// One line's code, cut into the spans a reader sees; `mood` carries what its first word stands in from the line before.
fn words(code: &str, lits: &[Lit], mood: &mut Mood) -> Vec<(usize, usize, Ink)> {
    let mut out: Vec<(usize, usize, Ink)> = Vec::new();
    let mut b = 0usize;
    let mut i = 0usize;
    while let Some(ch) = code[b..].chars().next() {
        if let Some(to) = lit_to(lits, i) {
            while i < to {
                match code[b..].chars().next() {
                    Some(c) => {
                        b += c.len_utf8();
                        i += 1;
                    }
                    None => break,
                }
            }
            mood.head = false;
            continue;
        }
        if ch.is_whitespace() {
            b += ch.len_utf8();
            i += 1;
            continue;
        }
        if ch == '$' {
            let (from, to) = variable(code, i);
            out.push((from, to, Ink::Keyword));
            while i < to {
                match code[b..].chars().next() {
                    Some(c) => {
                        b += c.len_utf8();
                        i += 1;
                    }
                    None => break,
                }
            }
            mood.head = false;
            continue;
        }
        if ch.is_ascii_digit() {
            let from = i;
            while let Some(c) = code[b..].chars().next() {
                if c.is_ascii_digit() || c == '.' {
                    b += c.len_utf8();
                    i += 1;
                } else {
                    break;
                }
            }
            out.push((from, i, Ink::Number));
            mood.head = false;
            continue;
        }
        if name(ch) {
            let from = i;
            let word_at = b;
            while let Some(c) = code[b..].chars().next() {
                if name(c) {
                    b += c.len_utf8();
                    i += 1;
                } else {
                    break;
                }
            }
            let word = &code[word_at..b];
            if KEYWORDS.contains(&word) {
                out.push((from, i, Ink::Keyword));
            // A word where a command stands is the command; its arguments are plain, and so is an assignment's own name.
            } else if mood.head && !mood.pattern && code[b..].chars().next() != Some('=') {
                out.push((from, i, Ink::Function));
            }
            mood.word(word);
            continue;
        }
        if ";|&<>!".contains(ch) {
            // `;;` closes a branch and opens the next pattern; a lone `;` ends the command.
            if ch == ';' && mood.cases > 0 && code[b + 1..].chars().next() == Some(';') {
                out.push((i, i + 2, Ink::Operator));
                b += 2;
                i += 2;
                mood.pattern = true;
                mood.head = false;
                continue;
            }
            out.push((i, i + 1, Ink::Operator));
            b += ch.len_utf8();
            i += 1;
            mood.head = match ch {
                // A pattern's `|` joins its alternatives; a pipeline's `|` opens a command.
                '|' => !mood.pattern,
                '<' | '>' => false,
                _ => true,
            };
            continue;
        }
        if "(){}[]=".contains(ch) {
            // A `(` right after `=` opens a data list; anywhere else it opens a subshell, where a command stands.
            let data =
                ch == '(' && code[..b].chars().rev().find(|c| !c.is_whitespace()) == Some('=');
            out.push((i, i + 1, Ink::Punctuation));
            b += ch.len_utf8();
            i += 1;
            mood.head = match ch {
                '(' => !data,
                ')' => {
                    mood.pattern = false;
                    true
                }
                '[' | ']' | '=' => false,
                _ => true,
            };
            continue;
        }
        b += ch.len_utf8();
        i += 1;
        mood.head = false;
    }
    out
}

// Whether a char belongs to a command's name: the letters, digits and marks a shell allows in one.
fn name(ch: char) -> bool {
    ch.is_alphanumeric() || "_-.:+@/".contains(ch)
}

// One line's marks, in its own UTF-16 columns: the char edges of each span walked once, left to right.
fn frames(line: usize, raw: &str, marks: Vec<(usize, usize, Ink)>) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut chars = raw.chars();
    let mut idx = 0usize;
    let mut col = 0usize;
    let mut cur = chars.next();
    for (from, to, ink) in marks {
        while idx < from {
            let Some(c) = cur else {
                break;
            };
            col += c.len_utf16();
            idx += 1;
            cur = chars.next();
        }
        let begin = col;
        while idx < to {
            let Some(c) = cur else {
                break;
            };
            col += c.len_utf16();
            idx += 1;
            cur = chars.next();
        }
        let end = col;
        if end > begin {
            out.push(Stained {
                line,
                from: begin,
                to: end,
                ink,
            });
        }
    }
    out
}

// The UTF-16 column of a char index on a line, or 0 when the index reaches past its end.
fn col_at(line: &str, index: usize) -> usize {
    let mut col = 0usize;
    let mut chars = line.chars();
    let mut i = 0usize;
    while i < index {
        match chars.next() {
            Some(c) => {
                col += c.len_utf16();
                i += 1;
            }
            None => return 0,
        }
    }
    col
}

// One variable reference, its `$` included: a name runs to its last name char, `$@`, `$?` and their kin are one char wider, and a lone `$` names nothing.
fn variable(code: &str, start: usize) -> (usize, usize) {
    let mut at = start + 1;
    let mut rest = code.chars().skip(at);
    match rest.next() {
        Some(c) if c.is_alphanumeric() || c == '_' => {
            at += 1;
            while let Some(c) = rest.next() {
                if c.is_alphanumeric() || c == '_' {
                    at += 1;
                } else {
                    break;
                }
            }
        }
        Some(_) => at += 1,
        None => {}
    }
    (start, at)
}
