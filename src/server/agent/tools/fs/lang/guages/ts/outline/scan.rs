// The TypeScript read: comments, strings, templates and regular expressions cut to blanks, their literals kept.

use crate::server::agent::tools::fs::lang::Ink;

// One literal the scan cut: its line, its char edges, and the ink it carries.
pub(crate) struct Lit {
    pub(crate) line: usize,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) ink: Ink,
}

// What one text reads as: its lines with every literal blanked, and the literals themselves.
pub(crate) struct Read {
    pub(crate) code: Vec<String>,
    pub(crate) lits: Vec<Lit>,
    pub(crate) raw: Vec<String>,
}

// The char index each line begins at.
fn starts(chars: &[char]) -> Vec<usize> {
    let mut out = vec![0];
    for (at, ch) in chars.iter().enumerate() {
        if *ch == '\n' {
            out.push(at + 1);
        }
    }
    out
}

// The line a char index stands on.
fn line_at(starts: &[usize], at: usize) -> usize {
    starts
        .partition_point(|start| *start <= at)
        .saturating_sub(1)
}

// Blank every char of one range, leaving the width it occupied standing.
fn cut(code: &mut [Vec<char>], starts: &[usize], from: usize, to: usize) {
    for at in from..to {
        let line = line_at(starts, at);
        let col = at - starts[line];
        if let Some(slot) = code.get_mut(line).and_then(|line| line.get_mut(col)) {
            *slot = ' ';
        }
    }
}

// One literal per line the range crosses.
fn picks(lits: &mut Vec<Lit>, starts: &[usize], len: usize, from: usize, to: usize, ink: Ink) {
    if from >= to {
        return;
    }
    for line in line_at(starts, from)..=line_at(starts, to - 1) {
        let begin = starts[line];
        let end = starts.get(line + 1).map_or(len, |next| next - 1);
        let first = from.max(begin);
        let last = to.min(end);
        if last <= first {
            continue;
        }
        lits.push(Lit {
            line,
            from: first - begin,
            to: last - begin,
            ink,
        });
    }
}

// The index one past the `*/` that closes a block comment opened at `at`.
fn close_block(chars: &[char], at: usize) -> usize {
    let mut probe = at + 2;
    while probe + 1 < chars.len() {
        if chars[probe] == '*' && chars[probe + 1] == '/' {
            return probe + 2;
        }
        probe += 1;
    }
    chars.len()
}

// The index one past a quoted literal opened at `at`. An escape swallows the char after it, so a `\` at a line's end carries the literal onto the next line; a plain quote stops at that end, and a template carries its own newlines.
fn close_quote(chars: &[char], at: usize, quote: char) -> usize {
    let mut probe = at + 1;
    while probe < chars.len() {
        let ch = chars[probe];
        if ch == '\\' {
            probe += 2;
            continue;
        }
        if ch == quote {
            return probe + 1;
        }
        if ch == '\n' && quote != '`' {
            return probe;
        }
        probe += 1;
    }
    chars.len()
}

// The index one past a regular expression opened at `at`: a character class keeps its own slashes, and the literal never leaves its line.
fn close_regex(chars: &[char], at: usize) -> usize {
    let mut probe = at + 1;
    let mut class = false;
    while probe < chars.len() {
        let ch = chars[probe];
        if ch == '\\' {
            probe += 2;
            continue;
        }
        match ch {
            '[' => class = true,
            ']' => class = false,
            '/' if !class => return probe + 1,
            '\n' => return probe,
            _ => {}
        }
        probe += 1;
    }
    chars.len()
}

// Whether a `/` after this char of code opens a regular expression rather than dividing: only where a value cannot end, so never after a name, a number or a closing bracket.
fn regex_ok(prev: Option<char>) -> bool {
    prev.is_none_or(|ch| "([{,;:=!&|?+-*%<>~^".contains(ch))
}

// One text read as code and as literals.
pub(crate) fn read(text: &str) -> Read {
    let raw: Vec<String> = text.lines().map(str::to_string).collect();
    let chars: Vec<char> = text.chars().collect();
    let at_start = starts(&chars);
    let mut code: Vec<Vec<char>> = raw.iter().map(|line| line.chars().collect()).collect();
    let mut lits: Vec<Lit> = Vec::new();
    let len = chars.len();
    let mut at = 0usize;
    let mut prev: Option<char> = None;
    while at < len {
        let ch = chars[at];
        let next = chars.get(at + 1).copied();
        let ink = if ch == '/' && next == Some('/') {
            let end = chars[at..]
                .iter()
                .position(|c| *c == '\n')
                .map_or(len, |gap| at + gap);
            Some((end, Ink::Comment))
        } else if ch == '/' && next == Some('*') {
            Some((close_block(&chars, at), Ink::Comment))
        } else if ch == '\'' || ch == '"' || ch == '`' {
            Some((close_quote(&chars, at, ch), Ink::String))
        } else if ch == '/' && regex_ok(prev) {
            let end = close_regex(&chars, at);
            (end > at + 1).then_some((end, Ink::String))
        } else {
            None
        };
        match ink {
            Some((end, ink)) => {
                cut(&mut code, &at_start, at, end);
                picks(&mut lits, &at_start, len, at, end, ink);
                at = end;
            }
            None => {
                if !ch.is_whitespace() {
                    prev = Some(ch);
                }
                at += 1;
            }
        }
    }
    Read {
        code: code
            .into_iter()
            .map(|line| line.into_iter().collect())
            .collect(),
        lits,
        raw,
    }
}
