// The shell language's own staining: comments, quotes, heredoc bodies, variables, keywords, calls and marks.

use std::path::Path;

use super::outline::{self, Lit};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, units};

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
    for (at, code) in read.code.iter().enumerate() {
        let Some(text) = raw.get(at) else {
            continue;
        };
        // A newline ends the statement, so a new line's first word stands where a command would.
        mood.head = true;
        let covered = covered(at, text, &read.lits);
        let mut marks = words(code, &covered, &mut mood);
        marks.extend(
            read.lits
                .iter()
                .filter(|lit| lit.line == at)
                .map(|lit| (lit.from, lit.to, lit.ink)),
        );
        marks.sort_by_key(|(from, _, _)| *from);
        out.extend(frames(at + 1, text, marks));
    }
    for sub in &read.subs {
        let base = {
            let line = raw.get(sub.line).copied().unwrap_or("");
            let (at, _) = units(line);
            at.get(sub.col).copied().unwrap_or(0)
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

// Which chars of one line stand inside a literal, and are read no further.
fn covered(line: usize, raw: &str, lits: &[Lit]) -> Vec<bool> {
    let mut out = vec![false; raw.chars().count()];
    for lit in lits.iter().filter(|lit| lit.line == line) {
        for at in lit.from..lit.to.min(out.len()) {
            out[at] = true;
        }
    }
    out
}

// One line's code, cut into the spans a reader sees; `mood` carries what its first word stands in from the line before.
fn words(code: &str, covered: &[bool], mood: &mut Mood) -> Vec<(usize, usize, Ink)> {
    let chars: Vec<char> = code.chars().collect();
    let mut out: Vec<(usize, usize, Ink)> = Vec::new();
    let mut at = 0usize;

    while at < chars.len() {
        let ch = chars[at];

        if covered.get(at).copied().unwrap_or(false) {
            while covered.get(at).copied().unwrap_or(false) {
                at += 1;
            }
            mood.head = false;
            continue;
        }
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        if ch == '$' {
            let (from, to) = variable(&chars, at);
            out.push((from, to, Ink::Keyword));
            at = to;
            mood.head = false;
            continue;
        }
        if ch.is_ascii_digit() {
            let from = at;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            out.push((from, at, Ink::Number));
            mood.head = false;
            continue;
        }
        if name(ch) {
            let from = at;
            while at < chars.len() && name(chars[at]) {
                at += 1;
            }
            let word: String = chars[from..at].iter().collect();
            if KEYWORDS.contains(&word.as_str()) {
                out.push((from, at, Ink::Keyword));
            // A word where a command stands is the command; its arguments are plain, and so is an assignment's own name.
            } else if mood.head && !mood.pattern && chars.get(at) != Some(&'=') {
                out.push((from, at, Ink::Function));
            }
            mood.word(&word);
            continue;
        }
        if ";|&<>!".contains(ch) {
            // `;;` closes a branch and opens the next pattern; a lone `;` ends the command.
            if ch == ';' && mood.cases > 0 && chars.get(at + 1) == Some(&';') {
                out.push((at, at + 2, Ink::Operator));
                at += 2;
                mood.pattern = true;
                mood.head = false;
                continue;
            }
            out.push((at, at + 1, Ink::Operator));
            at += 1;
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
                ch == '(' && chars[..at].iter().rev().find(|c| !c.is_whitespace()) == Some(&'=');
            out.push((at, at + 1, Ink::Punctuation));
            at += 1;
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
        at += 1;
        mood.head = false;
    }
    out
}

// Whether a char belongs to a command's name: the letters, digits and marks a shell allows in one.
fn name(ch: char) -> bool {
    ch.is_alphanumeric() || "_-.:+@/".contains(ch)
}

// One line's marks, in its own UTF-16 columns.
fn frames(line: usize, raw: &str, marks: Vec<(usize, usize, Ink)>) -> Vec<Stained> {
    let (at, _) = units(raw);
    let last = at.len() - 1;
    marks
        .into_iter()
        .filter_map(|(from, to, ink)| {
            let (from, to) = (at[from.min(last)], at[to.min(last)]);
            (to > from).then_some(Stained {
                line,
                from,
                to,
                ink,
            })
        })
        .collect()
}

// One variable reference, its `$` included: a name runs to its last name char, `$@`, `$?` and their kin are one char wider, and a lone `$` names nothing.
fn variable(chars: &[char], start: usize) -> (usize, usize) {
    let mut at = start + 1;
    match chars.get(at) {
        Some(c) if c.is_alphanumeric() || *c == '_' => {
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
        }
        Some(_) => at += 1,
        None => {}
    }
    (start, at.min(chars.len()))
}
