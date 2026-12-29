// The TOML parser: a zero-dependency TOML 1.0/1.1 syntax validator returning line and column on error.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Whether one text parses. Verdicts are cached by content hash.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

fn judge(text: &str) -> Outcome {
    let mut parser = Parser { src: text, pos: 0 };
    match parser.document() {
        Ok(()) => Outcome::Parsed,
        Err(err) => Outcome::Unparsed(err),
    }
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn eat(&mut self, prefix: &str) -> bool {
        if self.rest().starts_with(prefix) {
            self.pos += prefix.len();
            true
        } else {
            false
        }
    }

    fn err(&self, at: usize, message: impl Into<String>) -> Unparsed {
        let at = at.min(self.src.len());
        let head = &self.src[..at];
        let tail = head.rsplit('\n').next().unwrap_or("");
        Unparsed {
            line: Some(head.matches('\n').count() + 1),
            column: Some(tail.chars().count() + 1),
            message: message.into(),
        }
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    fn skip_comment(&mut self) {
        if self.peek() == Some(b'#') {
            while let Some(b) = self.peek() {
                if b == b'\n' || b == b'\r' {
                    break;
                }
                self.pos += 1;
            }
        }
    }

    fn skip_ws_nl_comments(&mut self) {
        loop {
            self.skip_ws();
            self.skip_comment();
            if self.eat("\r\n") || self.eat("\n") {
                continue;
            }
            break;
        }
    }

    fn expect_line_end(&mut self) -> Result<(), Unparsed> {
        self.skip_ws();
        self.skip_comment();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.pos += 1;
                Ok(())
            }
            Some(b'\r') => {
                self.pos += 1;
                if self.peek() == Some(b'\n') {
                    self.pos += 1;
                    Ok(())
                } else {
                    Err(self.err(self.pos, "expected '\\n' after '\\r'"))
                }
            }
            Some(_) => Err(self.err(self.pos, "expected newline or end of input")),
        }
    }

    fn document(&mut self) -> Result<(), Unparsed> {
        loop {
            self.skip_ws_nl_comments();
            let Some(b) = self.peek() else {
                return Ok(());
            };
            if b == b'[' {
                self.table_header()?;
            } else {
                self.key_value()?;
            }
            self.expect_line_end()?;
        }
    }

    fn table_header(&mut self) -> Result<(), Unparsed> {
        let array = self.eat("[[");
        if !array {
            self.pos += 1;
        }
        self.skip_ws();
        self.dotted_key()?;
        self.skip_ws();
        let close = if array { "]]" } else { "]" };
        if !self.eat(close) {
            return Err(self.err(self.pos, format!("expected `{close}`")));
        }
        Ok(())
    }

    fn key_value(&mut self) -> Result<(), Unparsed> {
        self.dotted_key()?;
        self.skip_ws();
        if !self.eat("=") {
            return Err(self.err(self.pos, "expected `=` after key"));
        }
        self.skip_ws();
        self.value()
    }

    fn dotted_key(&mut self) -> Result<(), Unparsed> {
        self.simple_key()?;
        loop {
            self.skip_ws();
            if !self.eat(".") {
                return Ok(());
            }
            self.skip_ws();
            self.simple_key()?;
        }
    }

    fn simple_key(&mut self) -> Result<(), Unparsed> {
        match self.peek() {
            Some(b'"') if !self.rest().starts_with("\"\"\"") => self.basic_string(),
            Some(b'\'') if !self.rest().starts_with("'''") => self.literal_string(),
            Some(b) if is_bare_key_byte(b) => {
                while self.peek().is_some_and(is_bare_key_byte) {
                    self.pos += 1;
                }
                Ok(())
            }
            _ => Err(self.err(self.pos, "expected key")),
        }
    }

    fn value(&mut self) -> Result<(), Unparsed> {
        if self.rest().starts_with("\"\"\"") {
            return self.multiline_basic_string();
        }
        if self.rest().starts_with("'''") {
            return self.multiline_literal_string();
        }
        match self.peek() {
            Some(b'"') => self.basic_string(),
            Some(b'\'') => self.literal_string(),
            Some(b'[') => self.array(),
            Some(b'{') => self.inline_table(),
            Some(_) => self.scalar(),
            None => Err(self.err(self.pos, "expected value")),
        }
    }

    fn basic_string(&mut self) -> Result<(), Unparsed> {
        let start = self.pos;
        self.pos += 1;
        while let Some(b) = self.bump() {
            match b {
                b'"' => return Ok(()),
                b'\\' => self.escape(false)?,
                b'\n' | b'\r' => return Err(self.err(start, "unterminated string")),
                _ => {}
            }
        }
        Err(self.err(start, "unterminated string"))
    }

    fn multiline_basic_string(&mut self) -> Result<(), Unparsed> {
        let start = self.pos;
        self.pos += 3;
        let _ = self.eat("\r\n") || self.eat("\n");
        while let Some(b) = self.peek() {
            if b == b'"' {
                let quotes = self.rest().bytes().take_while(|&c| c == b'"').count();
                if quotes >= 3 {
                    if quotes > 5 {
                        return Err(self.err(self.pos, "too many consecutive quotes"));
                    }
                    self.pos += quotes;
                    return Ok(());
                }
                self.pos += quotes;
                continue;
            }
            if b == b'\\' {
                self.pos += 1;
                self.escape(true)?;
                continue;
            }
            self.pos += 1;
        }
        Err(self.err(start, "unterminated multiline string"))
    }

    fn escape(&mut self, multiline: bool) -> Result<(), Unparsed> {
        let at = self.pos;
        let Some(b) = self.bump() else {
            return Err(self.err(at, "incomplete escape sequence"));
        };
        match b {
            b'b' | b't' | b'n' | b'f' | b'r' | b'e' | b'"' | b'\\' => Ok(()),
            b'x' => self.hex_digits(2),
            b'u' => self.hex_digits(4),
            b'U' => self.hex_digits(8),
            b' ' | b'\t' | b'\r' | b'\n' if multiline => {
                // Line-ending backslash trims all whitespace and newlines in multiline basic strings.
                let mut saw_nl = b == b'\n';
                if b == b'\r' && self.eat("\n") {
                    saw_nl = true;
                }
                while let Some(c) = self.peek() {
                    if c == b' ' || c == b'\t' {
                        self.pos += 1;
                    } else if self.eat("\r\n") || self.eat("\n") {
                        saw_nl = true;
                    } else {
                        break;
                    }
                }
                if saw_nl {
                    Ok(())
                } else {
                    Err(self.err(at, "invalid escape sequence"))
                }
            }
            _ => Err(self.err(at, "invalid escape sequence")),
        }
    }

    fn hex_digits(&mut self, count: usize) -> Result<(), Unparsed> {
        let at = self.pos;
        let Some(slice) = self.rest().get(..count) else {
            return Err(self.err(at, "incomplete hex escape"));
        };
        if !slice.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(self.err(at, "invalid hex escape"));
        }
        self.pos += count;
        Ok(())
    }

    fn literal_string(&mut self) -> Result<(), Unparsed> {
        let start = self.pos;
        self.pos += 1;
        while let Some(b) = self.bump() {
            match b {
                b'\'' => return Ok(()),
                b'\n' | b'\r' => return Err(self.err(start, "unterminated literal string")),
                _ => {}
            }
        }
        Err(self.err(start, "unterminated literal string"))
    }

    fn multiline_literal_string(&mut self) -> Result<(), Unparsed> {
        let start = self.pos;
        self.pos += 3;
        let _ = self.eat("\r\n") || self.eat("\n");
        while let Some(b) = self.peek() {
            if b == b'\'' {
                let quotes = self.rest().bytes().take_while(|&c| c == b'\'').count();
                if quotes >= 3 {
                    if quotes > 5 {
                        return Err(self.err(self.pos, "too many consecutive quotes"));
                    }
                    self.pos += quotes;
                    return Ok(());
                }
                self.pos += quotes;
                continue;
            }
            self.pos += 1;
        }
        Err(self.err(start, "unterminated multiline literal string"))
    }

    fn array(&mut self) -> Result<(), Unparsed> {
        self.pos += 1;
        loop {
            self.skip_ws_nl_comments();
            if self.eat("]") {
                return Ok(());
            }
            self.value()?;
            self.skip_ws_nl_comments();
            if self.eat(",") {
                continue;
            }
            if self.eat("]") {
                return Ok(());
            }
            return Err(self.err(self.pos, "expected `,` or `]` in array"));
        }
    }

    fn inline_table(&mut self) -> Result<(), Unparsed> {
        self.pos += 1;
        loop {
            self.skip_ws_nl_comments();
            if self.eat("}") {
                return Ok(());
            }
            self.key_value()?;
            self.skip_ws_nl_comments();
            if self.eat(",") {
                continue;
            }
            if self.eat("}") {
                return Ok(());
            }
            return Err(self.err(self.pos, "expected `,` or `}` in inline table"));
        }
    }

    fn scalar(&mut self) -> Result<(), Unparsed> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'#' | b',' | b']' | b'}') {
                break;
            }
            self.pos += 1;
        }
        let tok = &self.src[start..self.pos];
        if tok.is_empty() {
            return Err(self.err(start, "expected value"));
        }
        if tok == "true" || tok == "false" || is_number(tok) {
            return Ok(());
        }
        if is_date(tok) {
            // TOML allows a single space between date and time (`1979-05-27 07:32:00Z`).
            let saved = self.pos;
            if self.eat(" ") {
                let t_start = self.pos;
                while let Some(b) = self.peek() {
                    if matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'#' | b',' | b']' | b'}') {
                        break;
                    }
                    self.pos += 1;
                }
                if is_time_with_offset(&self.src[t_start..self.pos]) {
                    return Ok(());
                }
                self.pos = saved;
            }
            return Ok(());
        }
        if is_datetime(tok) || is_time(tok) {
            return Ok(());
        }
        Err(self.err(start, format!("invalid value `{tok}`")))
    }
}

fn is_bare_key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_number(tok: &str) -> bool {
    if matches!(tok, "inf" | "+inf" | "-inf" | "nan" | "+nan" | "-nan") {
        return true;
    }
    if let Some(rest) = tok.strip_prefix("0x") {
        return valid_digits(rest, |b| b.is_ascii_hexdigit());
    }
    if let Some(rest) = tok.strip_prefix("0o") {
        return valid_digits(rest, |b| matches!(b, b'0'..=b'7'));
    }
    if let Some(rest) = tok.strip_prefix("0b") {
        return valid_digits(rest, |b| matches!(b, b'0' | b'1'));
    }
    let body = tok
        .strip_prefix('+')
        .or_else(|| tok.strip_prefix('-'))
        .unwrap_or(tok);
    let (mantissa, exp) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    if let Some(e) = exp {
        let e = e
            .strip_prefix('+')
            .or_else(|| e.strip_prefix('-'))
            .unwrap_or(e);
        if !valid_digits(e, |b| b.is_ascii_digit()) {
            return false;
        }
    }
    match mantissa.split_once('.') {
        Some((int, frac)) => valid_dec_int(int) && valid_digits(frac, |b| b.is_ascii_digit()),
        None => valid_dec_int(mantissa),
    }
}

fn valid_dec_int(s: &str) -> bool {
    if !valid_digits(s, |b| b.is_ascii_digit()) {
        return false;
    }
    !(s.len() > 1 && s.starts_with('0'))
}

fn valid_digits(s: &str, ok: fn(u8) -> bool) -> bool {
    if s.is_empty() || s.starts_with('_') || s.ends_with('_') {
        return false;
    }
    let mut prev_under = false;
    for b in s.bytes() {
        if b == b'_' {
            if prev_under {
                return false;
            }
            prev_under = true;
        } else if ok(b) {
            prev_under = false;
        } else {
            return false;
        }
    }
    true
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
}

fn is_time(s: &str) -> bool {
    let (hms, frac) = match s.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    if let Some(f) = frac
        && (f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let b = hms.as_bytes();
    let hhmm = b.len() == 5
        && b[2] == b':'
        && b[..2].iter().all(u8::is_ascii_digit)
        && b[3..5].iter().all(u8::is_ascii_digit);
    let hhmmss = b.len() == 8
        && b[2] == b':'
        && b[5] == b':'
        && b[..2].iter().all(u8::is_ascii_digit)
        && b[3..5].iter().all(u8::is_ascii_digit)
        && b[6..8].iter().all(u8::is_ascii_digit);
    hhmm || hhmmss
}

fn is_time_with_offset(s: &str) -> bool {
    if let Some(head) = s.strip_suffix(['Z', 'z']) {
        return is_time(head);
    }
    if s.len() > 6 {
        let (head, tail) = s.split_at(s.len() - 6);
        let tb = tail.as_bytes();
        if matches!(tb[0], b'+' | b'-')
            && tb[3] == b':'
            && tb[1..3].iter().all(u8::is_ascii_digit)
            && tb[4..6].iter().all(u8::is_ascii_digit)
        {
            return is_time(head);
        }
    }
    is_time(s)
}

fn is_datetime(s: &str) -> bool {
    s.len() > 11
        && is_date(&s[..10])
        && matches!(s.as_bytes()[10], b'T' | b't')
        && is_time_with_offset(&s[11..])
}
