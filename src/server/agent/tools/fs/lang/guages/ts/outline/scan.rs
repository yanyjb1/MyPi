// The TypeScript/TSX/JSX read: comments, strings, templates, regexes and JSX markup cut to blanks, their literals kept.

use std::path::Path;

use crate::server::agent::tools::fs::lang::Ink;

// Whether a path uses JSX syntax (`tsx` or `jsx`).
pub(crate) fn is_jsx(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("tsx" | "jsx")
    )
}

// One literal the scan cut: its line, its char edges, and the ink it carries.
pub(crate) struct Lit {
    pub(crate) line: usize,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) ink: Ink,
}

// What one text reads as: its lines with every literal blanked, the literals themselves, and the file's own lines.
pub(crate) struct Read {
    code: String,
    code_spans: Vec<(usize, usize)>,
    raw: String,
    raw_spans: Vec<(usize, usize)>,
    lits: Vec<Lit>,
}

impl Read {
    // The code of one line by its 0-based index, literals blanked.
    pub(crate) fn at(&self, i: usize) -> &str {
        self.slice(&self.code, &self.code_spans, i)
    }

    // The file's own line by its 0-based index, literals intact.
    pub(crate) fn raw_at(&self, i: usize) -> &str {
        self.slice(&self.raw, &self.raw_spans, i)
    }

    // How many lines the text holds.
    pub(crate) fn len(&self) -> usize {
        self.code_spans.len()
    }

    // The literals of one line, left to right.
    pub(crate) fn lit_slice(&self, i: usize) -> &[Lit] {
        let lo = self.lits.partition_point(|lit| lit.line < i);
        let hi = self.lits.partition_point(|lit| lit.line <= i);
        &self.lits[lo..hi]
    }

    // Whether one line holds a comment and nothing else: its code is blank and a comment lies on it.
    pub(crate) fn noted(&self, i: usize) -> bool {
        self.lit_slice(i)
            .iter()
            .any(|lit| matches!(lit.ink, Ink::Comment))
            && self.at(i).trim().is_empty()
    }

    fn slice<'b>(&'b self, text: &'b str, spans: &[(usize, usize)], i: usize) -> &'b str {
        spans.get(i).map_or("", |&(a, b)| &text[a..b])
    }
}

// One text being blanked: a `&str` cursor over the source and one running buffer of its code and its raw lines.
pub(super) struct Blank<'a> {
    pub(super) text: &'a str,
    pub(super) at: usize,
    col: usize,
    code: String,
    raw: String,
    code_start: usize,
    raw_start: usize,
    code_spans: Vec<(usize, usize)>,
    raw_spans: Vec<(usize, usize)>,
    lits: Vec<Lit>,
    lit_on: bool,
    lit_line: usize,
    lit_from: usize,
    lit_ink: Ink,
    ended: bool,
}

impl<'a> Blank<'a> {
    pub(super) fn peek(&self, k: usize) -> Option<char> {
        self.text[self.at..].chars().nth(k)
    }

    // A carriage return that begins a CRLF, which a line's own text drops.
    pub(super) fn crlf(&self) -> bool {
        self.peek(0) == Some('\r') && self.peek(1) == Some('\n')
    }

    // Keep one character as code.
    pub(super) fn hold(&mut self, c: char) {
        self.code.push(c);
        self.raw.push(c);
        self.col += 1;
        self.at += c.len_utf8();
    }

    // Blank one character of a literal, keeping the width it stood on.
    pub(super) fn blank(&mut self, c: char) {
        self.code.push(' ');
        self.raw.push(c);
        self.col += 1;
        self.at += c.len_utf8();
    }

    pub(super) fn open(&mut self, ink: Ink) {
        self.lit_on = true;
        self.lit_line = self.code_spans.len();
        self.lit_from = self.col;
        self.lit_ink = ink;
    }

    // Close the literal and record its last line's segment, skipping an empty one so a blank line inside it names nothing.
    pub(super) fn shut(&mut self) {
        if self.lit_on && self.col > self.lit_from {
            self.lits.push(Lit {
                line: self.lit_line,
                from: self.lit_from,
                to: self.col,
                ink: self.lit_ink,
            });
        }
        self.lit_on = false;
    }

    // End the current line in both buffers and step over its newline, cutting this line's segment of a literal that crosses it.
    pub(super) fn eol(&mut self) {
        if self.lit_on && self.col > self.lit_from {
            self.lits.push(Lit {
                line: self.lit_line,
                from: self.lit_from,
                to: self.col,
                ink: self.lit_ink,
            });
        }
        self.code_spans.push((self.code_start, self.code.len()));
        self.code_start = self.code.len();
        self.raw_spans.push((self.raw_start, self.raw.len()));
        self.raw_start = self.raw.len();
        self.at += 1;
        self.col = 0;
        if self.lit_on {
            self.lit_line = self.code_spans.len();
            self.lit_from = 0;
        }
    }

    // A quoted literal from its opening char; a plain quote ends at the line, a template carries its own newlines.
    pub(super) fn quote(&mut self, open: char) {
        self.open(Ink::String);
        self.blank(open);
        while let Some(c) = self.peek(0) {
            if c == '\\' {
                self.blank(c);
                match self.peek(0) {
                    Some('\n') => self.eol(),
                    Some(_) if self.crlf() => {
                        self.at += 1;
                        self.eol();
                    }
                    Some(next) => self.blank(next),
                    None => {}
                }
                continue;
            }
            if c == open {
                self.blank(c);
                break;
            }
            if c == '\n' {
                if open == '`' {
                    self.eol();
                    continue;
                }
                break;
            }
            if self.crlf() {
                self.at += 1;
                if open == '`' {
                    self.eol();
                    continue;
                }
                break;
            }
            self.blank(c);
        }
        self.shut();
    }

    // A regular expression from its opening slash: a character class keeps its own slashes, and it never leaves its line.
    fn regex(&mut self) {
        self.open(Ink::String);
        self.blank('/');
        let mut class = false;
        while let Some(c) = self.peek(0) {
            if c == '\\' {
                self.blank(c);
                if let Some(next) = self.peek(0) {
                    self.blank(next);
                }
                continue;
            }
            match c {
                '[' => {
                    class = true;
                    self.blank(c);
                }
                ']' => {
                    class = false;
                    self.blank(c);
                }
                '/' if !class => {
                    self.blank(c);
                    break;
                }
                '\n' => break,
                _ if self.crlf() => break,
                _ => self.blank(c),
            }
        }
        self.shut();
    }

    // Flush the last line a text without a closing newline leaves in the buffer, and hand back its read.
    fn finish(mut self) -> Read {
        if !self.ended && !self.text.is_empty() {
            self.code_spans.push((self.code_start, self.code.len()));
            self.raw_spans.push((self.raw_start, self.raw.len()));
        }
        Read {
            code: self.code,
            code_spans: self.code_spans,
            raw: self.raw,
            raw_spans: self.raw_spans,
            lits: self.lits,
        }
    }
}

// Whether a `/` after this char of code opens a regular expression rather than dividing: only where a value cannot end, so never after a name, a number or a closing bracket.
fn regex_ok(prev: Option<char>) -> bool {
    prev.is_none_or(|ch| "([{,;:=!&|?+-*%<>~^".contains(ch))
}

// Whether the slash here opens a regular expression that closes on its own line; one whose next char ends the line is ordinary division.
fn regex_opens(blank: &Blank) -> bool {
    !matches!(blank.peek(1), None | Some('\n'))
}

pub(super) fn scan_code(blank: &mut Blank, jsx: bool, stop_at_brace: bool, depth: usize) {
    let mut prev: Option<char> = None;
    let mut prev_word = String::new();
    let mut in_word = false;
    let mut brace_depth = 0usize;
    while let Some(c) = blank.peek(0) {
        if c == '\n' {
            blank.eol();
            in_word = false;
            continue;
        }
        if blank.crlf() {
            blank.at += 1;
            continue;
        }
        if c == '/' && blank.peek(1) == Some('/') {
            blank.open(Ink::Comment);
            blank.blank('/');
            blank.blank('/');
            while let Some(ch) = blank.peek(0) {
                if ch == '\n' || blank.crlf() {
                    break;
                }
                blank.blank(ch);
            }
            blank.shut();
            in_word = false;
        } else if c == '/' && blank.peek(1) == Some('*') {
            blank.open(Ink::Comment);
            blank.blank('/');
            blank.blank('*');
            while blank.at < blank.text.len() {
                if blank.peek(0) == Some('*') && blank.peek(1) == Some('/') {
                    blank.blank('*');
                    blank.blank('/');
                    break;
                }
                if blank.peek(0) == Some('\n') {
                    blank.eol();
                    continue;
                }
                if blank.crlf() {
                    blank.at += 1;
                    continue;
                }
                let ch = blank.peek(0).unwrap_or('\0');
                blank.blank(ch);
            }
            blank.shut();
            in_word = false;
        } else if c == '\'' || c == '"' || c == '`' {
            blank.quote(c);
            prev = Some(c);
            prev_word.clear();
            in_word = false;
        } else if jsx && c == '<' && super::jsx::opens(blank, prev, &prev_word) {
            super::jsx::scan(blank, depth + 1);
            prev = Some(')');
            prev_word.clear();
            in_word = false;
        } else if c == '/' && regex_ok(prev) && regex_opens(blank) {
            blank.regex();
            prev = Some('/');
            prev_word.clear();
            in_word = false;
        } else {
            if stop_at_brace {
                if c == '{' {
                    brace_depth += 1;
                } else if c == '}' {
                    if brace_depth == 0 {
                        blank.hold('}');
                        return;
                    }
                    brace_depth -= 1;
                }
            }
            blank.hold(c);
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '$') {
                if !in_word {
                    prev_word.clear();
                    in_word = true;
                }
                prev_word.push(c);
                prev = Some(c);
            } else if c.is_whitespace() {
                in_word = false;
            } else {
                prev = Some(c);
                prev_word.clear();
                in_word = false;
            }
        }
    }
}

// One text read as code and as literals; the code keeps every line's width with each literal blanked in place.
pub(crate) fn read(text: &str, jsx: bool) -> Read {
    let mut blank = Blank {
        text,
        at: 0,
        col: 0,
        code: String::with_capacity(text.len()),
        raw: String::with_capacity(text.len()),
        code_start: 0,
        raw_start: 0,
        code_spans: Vec::new(),
        raw_spans: Vec::new(),
        lits: Vec::new(),
        lit_on: false,
        lit_line: 0,
        lit_from: 0,
        lit_ink: Ink::Comment,
        ended: text.ends_with('\n'),
    };
    scan_code(&mut blank, jsx, false, 0);
    blank.finish()
}
