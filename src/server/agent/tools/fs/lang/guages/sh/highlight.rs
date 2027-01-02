// The shell language's own staining: comments, quotes, heredoc bodies, variables, keywords, calls and marks.

use std::path::Path;

use super::outline::{self, Lit};
use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, stain_line, units};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

// The words the shell reserves in command position. A builtin is a command like any other, and paints as one.
const KEYWORDS: &[&str] = &[
    "case", "coproc", "do", "done", "elif", "else", "esac", "fi", "for", "function", "if",
    "select", "then", "time", "until", "while",
];

// The words that put the next word back where a command would stand.
const HEADS: &[&str] = &["do", "elif", "else", "if", "then", "time", "until", "while"];

// What the next word of a line stands in: where a command would, a case's pattern list, or expecting `in` after `for`/`case`/`select`.
#[derive(Clone, Copy)]
struct Mood {
    // Whether the next word stands where a command would.
    head: bool,
    // How many `case` bodies are open.
    cases: usize,
    // Whether the open `case` is still reading its patterns.
    pattern: bool,
    // Countdown for `for <var> in` / `case <val> in` / `select <var> in`: 2 right after the keyword, 1 right after the subject word.
    expect_in: u8,
    // Whether we just saw a command-prefix assignment `VAR=`, so after its value word the next word is still in command position.
    assign_val: bool,
}

impl Mood {
    fn keyword(&mut self, word: &str) {
        self.assign_val = false;
        self.head = HEADS.contains(&word) || word == "function";
        match word {
            "case" => {
                self.cases += 1;
                self.pattern = false;
                self.expect_in = 2;
            }
            "for" | "select" => {
                self.expect_in = 2;
            }
            "in" => {
                self.expect_in = 0;
                if self.cases > 0 {
                    self.pattern = true;
                }
            }
            "esac" => {
                self.cases = self.cases.saturating_sub(1);
                self.pattern = false;
                self.expect_in = 0;
            }
            _ => {
                self.expect_in = 0;
            }
        }
    }

    fn arg(&mut self) {
        if self.expect_in > 0 {
            self.expect_in -= 1;
        }
        if self.assign_val {
            self.assign_val = false;
            self.head = true;
        } else {
            self.head = false;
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
        expect_in: 0,
        assign_val: false,
    };
    for at in 0..read.code.len() {
        let Some(text) = raw.get(at) else {
            continue;
        };
        // A newline ends the statement, so a new line's first word stands where a command would.
        mood.head = true;
        mood.assign_val = false;
        let mut marks = words(read.code.at(at), read.lit_slice(at), &mut mood);
        marks.extend(
            read.lit_slice(at)
                .iter()
                .map(|lit| (lit.from, lit.to, lit.ink)),
        );
        marks.sort_by_key(|(from, _, _)| *from);
        out.extend(stain_line(at + 1, text, marks));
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
            advance_to(code, &mut b, &mut i, to);
            mood.arg();
            continue;
        }
        if ch.is_whitespace() {
            b += ch.len_utf8();
            i += 1;
            continue;
        }
        if ch == '$' {
            let from = i;
            let (next_b, next_i) = scan_variable(code, b, i);
            out.push((from, next_i, Ink::Variable));
            b = next_b;
            i = next_i;
            mood.arg();
            continue;
        }
        if ";|&<>!".contains(ch) {
            mood.assign_val = false;
            mood.expect_in = 0;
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
            match ch {
                '=' => {
                    // Empty assignment `FOO= cmd` returns to command position on whitespace.
                    if mood.assign_val && code[b..].chars().next().is_none_or(char::is_whitespace) {
                        mood.assign_val = false;
                        mood.head = true;
                    } else {
                        mood.head = false;
                    }
                }
                '(' => {
                    mood.assign_val = false;
                    mood.head = !data;
                }
                ')' => {
                    mood.assign_val = false;
                    mood.pattern = false;
                    mood.head = true;
                }
                '[' | ']' => {
                    mood.assign_val = false;
                    mood.head = false;
                }
                _ => {
                    mood.assign_val = false;
                    mood.head = true;
                }
            }
            continue;
        }
        // Scan one full shell word up to whitespace, a literal, `$`, or a shell metacharacter.
        let from = i;
        let word_at = b;
        while let Some(c) = code[b..].chars().next() {
            if c.is_whitespace()
                || lit_to(lits, i).is_some()
                || c == '$'
                || ";|&<>!(){}[]=".contains(c)
            {
                break;
            }
            b += c.len_utf8();
            i += 1;
        }
        let word = &code[word_at..b];
        if word.is_empty() {
            b += ch.len_utf8();
            i += 1;
            mood.arg();
            continue;
        }
        if is_number(word) {
            out.push((from, i, Ink::Number));
            mood.arg();
            continue;
        }
        if mood.expect_in == 1 && word == "in" {
            out.push((from, i, Ink::Keyword));
            mood.keyword("in");
            continue;
        }
        if mood.head && !mood.pattern && KEYWORDS.contains(&word) {
            out.push((from, i, Ink::Keyword));
            mood.keyword(word);
            continue;
        }
        if mood.head && !mood.pattern {
            if code[b..].starts_with('=') && is_ident(word) {
                out.push((from, i, Ink::Variable));
                mood.head = false;
                mood.assign_val = true;
            } else {
                out.push((from, i, Ink::Function));
                mood.arg();
            }
            continue;
        }
        mood.arg();
    }
    out
}

// Whether a complete shell word is a pure integer or decimal number (never half of `20p,30p` or `2026-01-03`).
fn is_number(word: &str) -> bool {
    let mut dots = 0usize;
    let mut digits = 0usize;
    for b in word.bytes() {
        if b.is_ascii_digit() {
            digits += 1;
        } else if b == b'.' && dots == 0 {
            dots += 1;
        } else {
            return false;
        }
    }
    digits > 0 && !word.starts_with('.') && !word.ends_with('.')
}

fn is_ident(word: &str) -> bool {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn advance_to(code: &str, b: &mut usize, i: &mut usize, to: usize) {
    while *i < to {
        match code[*b..].chars().next() {
            Some(c) => {
                *b += c.len_utf8();
                *i += 1;
            }
            None => break,
        }
    }
}

// One variable reference starting at `$`: `$name`, `$@`, `$?` and their kin, scanned directly from byte offset `start_b`.
fn scan_variable(code: &str, start_b: usize, start_i: usize) -> (usize, usize) {
    let mut b = start_b + 1;
    let mut i = start_i + 1;
    let Some(first) = code[b..].chars().next() else {
        return (b, i);
    };
    if first.is_alphanumeric() || first == '_' {
        while let Some(c) = code[b..].chars().next() {
            if c.is_alphanumeric() || c == '_' {
                b += c.len_utf8();
                i += 1;
            } else {
                break;
            }
        }
    } else {
        b += first.len_utf8();
        i += 1;
    }
    (b, i)
}
