// The Markdown language's own staining: headings, quote and list marks, emphasis, links, code and its fences.

use std::path::{Path, PathBuf};

use crate::server::agent::tools::fs::lang::{self, Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight {
    scan,
    runs: Some(runs),
};

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    let mut watch = FenceWatch::default();
    for line in text.lines() {
        match watch.step_line(line) {
            LineEvent::Prose(number) => line_spans(number, line, &mut out),
            LineEvent::Open(number) => out.push(Stained {
                line: number,
                from: lead(line).col,
                to: width(line),
                ink: Ink::Punctuation,
            }),
            LineEvent::Closed(number, fence) => {
                out.extend(fence.stains());
                out.push(Stained {
                    line: number,
                    from: lead(line).col,
                    to: width(line),
                    ink: Ink::Punctuation,
                });
            }
            LineEvent::Body => {}
        }
    }
    if let Some(fence) = watch.finish() {
        out.extend(fence.stains());
    }
    out
}

// The lines this text draws as code, fences and their bodies, at their own 1-based numbers.
fn runs(text: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<(char, usize)> = None;
    let mut from = 1usize;
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        if let Some((mark, run)) = open {
            if super::outline::closes(line, mark, run) {
                out.push((from, number));
                open = None;
            }
            continue;
        }
        if let Some((mark, run)) = super::outline::fence(line) {
            from = number;
            open = Some((mark, run));
        }
    }
    if open.is_some() {
        out.push((from, text.lines().count()));
    }
    out
}

// A closed (or flushed) fenced code block, ready to highlight outside any lock.
pub(crate) struct ClosedFence {
    line: usize,
    name: Option<String>,
    lines: Vec<String>,
}

impl ClosedFence {
    // The body's stains, asked of the language the fence named, in the whole text's own line numbers; nothing when the fence named none, when no language answers to that name, when the named one knows no syntax, or when it is this language itself, since a document inside a document ends there.
    pub(crate) fn stains(&self) -> Vec<Stained> {
        let Some(name) = self.name.as_deref() else {
            return Vec::new();
        };
        let Some(inner) = lang::named(name) else {
            return Vec::new();
        };
        if std::ptr::eq(inner, &super::LANGUAGE) {
            return Vec::new();
        }
        let Some(highlight) = inner.highlight else {
            return Vec::new();
        };
        let refs: Vec<&str> = self.lines.iter().map(String::as_str).collect();
        let mut stains = (highlight.scan)(&refs.join("\n"), &fence_path(inner, name));
        for span in &mut stains {
            span.line += self.line;
        }
        stains
    }
}

enum LineEvent {
    Prose(usize),
    Open(usize),
    Body,
    Closed(usize, ClosedFence),
}

// Single source of truth for Markdown fence tracking: used both incrementally by the relay and whole-text by `scan`.
#[derive(Default)]
pub(crate) struct FenceWatch {
    partial: String,
    line: usize,
    open: Option<OpenBuf>,
}

struct OpenBuf {
    mark: char,
    run: usize,
    line: usize,
    name: Option<String>,
    lines: Vec<String>,
}

impl FenceWatch {
    pub(crate) fn push(&mut self, chunk: &str) -> Vec<ClosedFence> {
        self.partial.push_str(chunk);
        let mut closed = Vec::new();
        while let Some(pos) = self.partial.find('\n') {
            let mut line: String = self.partial.drain(..=pos).collect();
            if line.ends_with('\n') {
                line.pop();
            }
            if line.ends_with('\r') {
                line.pop();
            }
            if let LineEvent::Closed(_, fence) = self.step_line(&line) {
                closed.push(fence);
            }
        }
        closed
    }

    fn step_line(&mut self, line: &str) -> LineEvent {
        self.line += 1;
        let number = self.line;
        if let Some(open) = self.open.as_mut() {
            if super::outline::closes(line, open.mark, open.run) {
                let done = self.open.take().expect("open fence checked");
                return LineEvent::Closed(
                    number,
                    ClosedFence {
                        line: done.line,
                        name: done.name,
                        lines: done.lines,
                    },
                );
            }
            open.lines.push(line.to_string());
            return LineEvent::Body;
        }
        if let Some((mark, run)) = super::outline::fence(line) {
            self.open = Some(OpenBuf {
                mark,
                run,
                line: number,
                name: super::outline::info(line, mark),
                lines: Vec::new(),
            });
            return LineEvent::Open(number);
        }
        LineEvent::Prose(number)
    }

    fn finish(self) -> Option<ClosedFence> {
        let open = self.open?;
        Some(ClosedFence {
            line: open.line,
            name: open.name,
            lines: open.lines,
        })
    }
}

// A path carrying the word a fence wrote as its suffix, so a language over several file kinds reads the kind from the name it was given; a word naming the language alone takes its first suffix.
fn fence_path(one: &lang::Language, name: &str) -> PathBuf {
    let suffix = one
        .suffixes
        .iter()
        .copied()
        .find(|suffix| suffix.eq_ignore_ascii_case(name))
        .or_else(|| one.suffixes.first().copied())
        .unwrap_or(name);
    PathBuf::from(format!("fence.{suffix}"))
}

fn line_spans(line: usize, raw: &str, out: &mut Vec<Stained>) {
    let mut at = lead(raw);
    // A heading is its own mark and its whole text.
    if at.peek() == Some('#') {
        let mut marks = at;
        while marks.peek() == Some('#') {
            marks.bump();
        }
        if marks.peek() == Some(' ') {
            out.push(Stained {
                line,
                from: at.col,
                to: width(raw),
                ink: Ink::Keyword,
            });
            return;
        }
    }
    if at.peek() == Some('>') {
        out.push(Stained {
            line,
            from: at.col,
            to: width(raw),
            ink: Ink::Comment,
        });
        return;
    }
    if let Some('-') | Some('*') | Some('+') = at.peek() {
        let mut bullet = at;
        bullet.bump();
        if matches!(bullet.peek(), None | Some(' ' | '\t')) {
            out.push(Stained {
                line,
                from: at.col,
                to: bullet.col,
                ink: Ink::Punctuation,
            });
            at = bullet;
        }
    }
    if at.peek().is_some_and(|ch| ch.is_ascii_digit()) {
        let mut step = at;
        while step
            .peek()
            .is_some_and(|ch| ch.is_ascii_digit() || ch == '.')
        {
            step.bump();
        }
        if step.peek() == Some(' ') {
            out.push(Stained {
                line,
                from: at.col,
                to: step.col,
                ink: Ink::Punctuation,
            });
            at = step;
        }
    }
    while let Some(ch) = at.peek() {
        if ch == '`' {
            let mut end = at;
            end.bump();
            let mut closed = false;
            while let Some(one) = end.peek() {
                if one == '`' {
                    closed = true;
                    break;
                }
                end.bump();
            }
            if !closed {
                at.bump();
                continue;
            }
            end.bump();
            out.push(Stained {
                line,
                from: at.col,
                to: end.col,
                ink: Ink::String,
            });
            at = end;
            continue;
        }
        if ch == '[' {
            let mut close = at;
            close.bump();
            let mut marked = false;
            while let Some(one) = close.peek() {
                if one == ']' {
                    marked = true;
                    break;
                }
                close.bump();
            }
            if marked {
                let mut after = close;
                after.bump();
                if after.peek() == Some('(') {
                    let mut tail = after;
                    tail.bump();
                    while let Some(one) = tail.peek() {
                        if one == ')' {
                            break;
                        }
                        tail.bump();
                    }
                    let mut end = tail;
                    if end.peek() == Some(')') {
                        end.bump();
                    }
                    out.push(Stained {
                        line,
                        from: at.col,
                        to: end.col,
                        ink: Ink::Function,
                    });
                    at = end;
                    continue;
                }
            }
        }
        if ch == '*' || ch == '_' || ch == '~' {
            let mut run = at;
            while run.peek() == Some(ch) {
                run.bump();
            }
            out.push(Stained {
                line,
                from: at.col,
                to: run.col,
                ink: Ink::Operator,
            });
            at = run;
            continue;
        }
        at.bump();
    }
}

// A line's indent, read the way a front end counts: its bytes taken as a count of chars.
fn lead(line: &str) -> Cursor<'_> {
    Cursor::opened(line, line.len() - line.trim_start().len())
}

// A line's width in a front end's units, which counts a char by what it costs there.
fn width(line: &str) -> usize {
    line.chars().map(char::len_utf16).sum()
}

// A byte cursor carrying the column a front end counts, so no line is copied out to scan it.
#[derive(Clone, Copy)]
struct Cursor<'a> {
    text: &'a str,
    at: usize,
    col: usize,
}

impl<'a> Cursor<'a> {
    // The cursor standing on this line's `nth` char; a line shorter than that leaves it at the end.
    fn opened(text: &'a str, nth: usize) -> Self {
        let mut held = Self {
            text,
            at: 0,
            col: 0,
        };
        for _ in 0..nth {
            if held.bump().is_none() {
                break;
            }
        }
        held
    }

    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.at += ch.len_utf8();
        self.col += ch.len_utf16();
        Some(ch)
    }
}
