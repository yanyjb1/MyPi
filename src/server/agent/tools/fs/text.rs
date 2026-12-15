// Pure text primitives: line endings (EOL), line splitting, and 1-based range clamping/formatting.

use std::borrow::Cow;

// What a file's lines end in. A file that carries any CRLF is written back as all CRLF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Eol {
    Lf,
    Crlf,
}

impl Eol {
    // The ending this text is written with.
    pub(crate) fn of(text: &str) -> Self {
        if text.contains("\r\n") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }

    // The text with every line ending read as a plain newline: what the tools edit and the languages parse.
    pub(crate) fn plain(self, text: &str) -> Cow<'_, str> {
        if !text.contains('\r') {
            return Cow::Borrowed(text);
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('\r') {
            out.push_str(&rest[..at]);
            out.push('\n');
            rest = rest[at + 1..].strip_prefix('\n').unwrap_or(&rest[at + 1..]);
        }
        out.push_str(rest);
        Cow::Owned(out)
    }

    // The text with every line ending written as this one. A text already in another ending is read as plain first.
    pub(crate) fn write(self, text: &str) -> String {
        let plain = self.plain(text);
        match self {
            Self::Lf => plain.into_owned(),
            Self::Crlf => {
                let mut out = String::with_capacity(plain.len() + plain.len() / 16);
                for (at, line) in plain.split('\n').enumerate() {
                    if at > 0 {
                        out.push_str("\r\n");
                    }
                    out.push_str(line);
                }
                out
            }
        }
    }
}

// Which line (1-based) a byte position sits on.
pub(crate) fn line_of(text: &str, pos: usize) -> usize {
    text[..pos.min(text.len())].matches('\n').count() + 1
}

// A text's lines, with no empty line for the newline that ends it.
pub(crate) fn lines_of(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    lines
}

// `first-last`, or the single line number when both are equal.
pub(crate) fn span(first: usize, last: usize) -> String {
    if last > first {
        format!("{first}-{last}")
    } else {
        first.to_string()
    }
}

// Clamp a 1-based inclusive range against a file of `len` lines; `None` when empty or inverted.
pub(crate) fn clamp_range(len: usize, first: usize, last: usize) -> Option<(usize, usize)> {
    if len == 0 || last < first {
        return None;
    }
    let first = first.clamp(1, len);
    let last = last.min(len);
    (first <= last).then_some((first, last))
}

// The owned lines of a 1-based inclusive range.
pub(crate) fn take_lines(lines: &[&str], first: usize, last: usize) -> Vec<String> {
    let Some((first, last)) = clamp_range(lines.len(), first, last) else {
        return Vec::new();
    };
    lines[first - 1..last]
        .iter()
        .map(|line| (*line).to_string())
        .collect()
}
