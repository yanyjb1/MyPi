// JSX/TSX element scanning: tags, attributes, fragments, and nested `{...}` code expressions.

use crate::server::agent::tools::fs::lang::Ink;

use super::scan::{Blank, scan_code};

// Keywords after which `<` opens a JSX element instead of a comparison operator.
const JSX_LEADERS: &[&str] = &[
    "return", "yield", "await", "case", "default", "else", "throw", "in", "of",
];

// Whether `<` at the current position starts a JSX element or fragment rather than `<` comparison or a TSX generic arrow.
pub(super) fn opens(blank: &Blank, prev: Option<char>, prev_word: &str) -> bool {
    let ok = prev.is_none_or(|ch| "([{,;:=!&|?+-*%<>~^".contains(ch))
        || JSX_LEADERS.contains(&prev_word);
    if !ok {
        return false;
    }
    let rest = &blank.text[blank.at + 1..];
    if rest.starts_with('>') {
        return true;
    }
    let Some(first) = rest.chars().next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || matches!(first, '_' | '$')) {
        return false;
    }
    let name_len: usize = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | '-'))
        .map(char::len_utf8)
        .sum();
    let after = rest[name_len..].trim_start();
    if after.starts_with(',') {
        return false;
    }
    if after
        .strip_prefix("extends")
        .is_some_and(|tail| tail.starts_with(|c: char| c.is_whitespace()))
    {
        return false;
    }
    after.starts_with(['>', '/', '{', '<'])
        || after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '$'))
}

fn tag_ink(name: &str) -> Ink {
    if name.chars().next().is_some_and(char::is_uppercase) {
        Ink::Type
    } else {
        Ink::Keyword
    }
}

fn scan_tag_name(blank: &mut Blank) {
    let start = blank.at;
    let len: usize = blank.text[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | '-' | ':'))
        .map(char::len_utf8)
        .sum();
    if len == 0 {
        return;
    }
    let ink = tag_ink(&blank.text[start..start + len]);
    blank.open(ink);
    while blank.at < start + len {
        if let Some(ch) = blank.peek(0) {
            blank.blank(ch);
        } else {
            break;
        }
    }
    blank.shut();
}

// Scan one JSX element (or fragment) and its children; expressions inside `{...}` re-enter normal code scanning.
pub(super) fn scan(blank: &mut Blank, depth: usize) {
    if depth > 64 {
        if let Some(c) = blank.peek(0) {
            blank.blank(c);
        }
        return;
    }
    blank.open(Ink::Punctuation);
    blank.blank('<');
    blank.shut();
    if blank.peek(0) == Some('>') {
        blank.open(Ink::Punctuation);
        blank.blank('>');
        blank.shut();
    } else {
        scan_tag_name(blank);
        // Optional TSX generic arguments on a component tag, e.g. `<List<Item> ...>`.
        if blank.peek(0) == Some('<') {
            let mut angle = 0usize;
            blank.open(Ink::Type);
            while let Some(c) = blank.peek(0) {
                if c == '\n' {
                    blank.eol();
                    continue;
                }
                if blank.crlf() {
                    blank.at += 1;
                    continue;
                }
                blank.blank(c);
                if c == '<' {
                    angle += 1;
                } else if c == '>' {
                    angle = angle.saturating_sub(1);
                    if angle == 0 {
                        break;
                    }
                }
            }
            blank.shut();
        }
        let mut self_closing = false;
        while let Some(c) = blank.peek(0) {
            if c == '\n' {
                blank.eol();
            } else if blank.crlf() {
                blank.at += 1;
            } else if c.is_whitespace() {
                blank.blank(c);
            } else if c == '/' && blank.peek(1) == Some('>') {
                blank.open(Ink::Punctuation);
                blank.blank('/');
                blank.blank('>');
                blank.shut();
                self_closing = true;
                break;
            } else if c == '>' {
                blank.open(Ink::Punctuation);
                blank.blank('>');
                blank.shut();
                break;
            } else if c == '=' {
                blank.open(Ink::Operator);
                blank.blank('=');
                blank.shut();
            } else if c == '"' || c == '\'' {
                blank.quote(c);
            } else if c == '{' {
                blank.hold('{');
                scan_code(blank, true, true, depth + 1);
            } else if c.is_ascii_alphabetic() || matches!(c, '_' | '$') {
                blank.open(Ink::Type);
                while let Some(ch) = blank.peek(0) {
                    if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$' | '-' | ':') {
                        blank.blank(ch);
                    } else {
                        break;
                    }
                }
                blank.shut();
            } else {
                blank.blank(c);
            }
        }
        if self_closing {
            return;
        }
    }
    // Element body: plain text stays blanked and uncolored, `{...}` re-enters code, nested `<...>` recurses.
    while let Some(c) = blank.peek(0) {
        if c == '\n' {
            blank.eol();
        } else if blank.crlf() {
            blank.at += 1;
        } else if c == '<' && blank.peek(1) == Some('/') {
            blank.open(Ink::Punctuation);
            blank.blank('<');
            blank.blank('/');
            blank.shut();
            scan_tag_name(blank);
            while let Some(ch) = blank.peek(0) {
                if ch == '\n' {
                    blank.eol();
                } else if blank.crlf() {
                    blank.at += 1;
                } else if ch == '>' {
                    blank.open(Ink::Punctuation);
                    blank.blank('>');
                    blank.shut();
                    break;
                } else {
                    blank.blank(ch);
                }
            }
            return;
        } else if c == '<'
            && blank
                .peek(1)
                .is_some_and(|n| n == '>' || n.is_ascii_alphabetic() || matches!(n, '_' | '$'))
        {
            scan(blank, depth + 1);
        } else if c == '{' {
            blank.hold('{');
            scan_code(blank, true, true, depth + 1);
        } else {
            blank.blank(c);
        }
    }
}
