// Zero-dependency JSONC and JSON5 syntax validator returning line and column on error.

use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

const MAX_DEPTH: usize = 256;

// Validate a JSONC (`json5 == false`) or JSON5 (`json5 == true`) document.
pub(crate) fn judge(text: &str, json5: bool) -> Outcome {
    let mut parser = Parser {
        src: text,
        pos: 0,
        json5,
        depth: 0,
    };
    match parser.document() {
        Ok(()) => Outcome::Parsed,
        Err(err) => Outcome::Unparsed(err),
    }
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    json5: bool,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        Some(ch)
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

    fn skip_ws_and_comments(&mut self) -> Result<(), Unparsed> {
        loop {
            while let Some(ch) = self.peek_char() {
                let ws = if self.json5 {
                    ch.is_whitespace() || ch == '\u{FEFF}'
                } else {
                    matches!(ch, ' ' | '\t' | '\r' | '\n')
                };
                if ws {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            }
            if self.rest().starts_with("//") {
                self.pos += 2;
                while let Some(ch) = self.peek_char() {
                    if matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                        break;
                    }
                    self.pos += ch.len_utf8();
                }
                continue;
            }
            if self.rest().starts_with("/*") {
                let start = self.pos;
                self.pos += 2;
                match self.rest().find("*/") {
                    Some(end) => {
                        self.pos += end + 2;
                        continue;
                    }
                    None => return Err(self.err(start, "unterminated block comment")),
                }
            }
            return Ok(());
        }
    }

    fn document(&mut self) -> Result<(), Unparsed> {
        self.skip_ws_and_comments()?;
        self.value()?;
        self.skip_ws_and_comments()?;
        if self.pos < self.src.len() {
            return Err(self.err(self.pos, "unexpected trailing token"));
        }
        Ok(())
    }

    fn value(&mut self) -> Result<(), Unparsed> {
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string(b'"'),
            Some(b'\'') if self.json5 => self.string(b'\''),
            Some(b't') if self.eat_word("true") => Ok(()),
            Some(b'f') if self.eat_word("false") => Ok(()),
            Some(b'n') if self.eat_word("null") => Ok(()),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'+' | b'.' | b'I' | b'N') if self.json5 => self.number(),
            Some(_) => Err(self.err(self.pos, "expected value")),
            None => Err(self.err(self.pos, "unexpected end of input")),
        }
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if !self.rest().starts_with(word) {
            return false;
        }
        let after = &self.rest()[word.len()..];
        if after.chars().next().is_some_and(is_ident_part) {
            return false;
        }
        self.pos += word.len();
        true
    }

    fn object(&mut self) -> Result<(), Unparsed> {
        if self.depth >= MAX_DEPTH {
            return Err(self.err(self.pos, "nesting depth limit exceeded"));
        }
        self.depth += 1;
        self.pos += 1;
        let res = self.object_body();
        self.depth -= 1;
        res
    }

    fn object_body(&mut self) -> Result<(), Unparsed> {
        loop {
            self.skip_ws_and_comments()?;
            if self.peek() == Some(b'}') {
                self.pos += 1;
                return Ok(());
            }
            self.object_key()?;
            self.skip_ws_and_comments()?;
            if self.peek() != Some(b':') {
                return Err(self.err(self.pos, "expected `:` after object key"));
            }
            self.pos += 1;
            self.skip_ws_and_comments()?;
            self.value()?;
            self.skip_ws_and_comments()?;
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(());
                }
                _ => return Err(self.err(self.pos, "expected `,` or `}` in object")),
            }
        }
    }

    fn object_key(&mut self) -> Result<(), Unparsed> {
        match self.peek() {
            Some(b'"') => self.string(b'"'),
            Some(b'\'') if self.json5 => self.string(b'\''),
            Some(_) if self.json5 => self.identifier_key(),
            _ => Err(self.err(self.pos, "expected object key")),
        }
    }

    fn identifier_key(&mut self) -> Result<(), Unparsed> {
        let start = self.pos;
        let Some(first) = self.peek_char() else {
            return Err(self.err(start, "expected object key"));
        };
        if !is_ident_start(first) {
            return Err(self.err(start, "expected object key"));
        }
        self.pos += first.len_utf8();
        while let Some(ch) = self.peek_char() {
            if is_ident_part(ch) {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        Ok(())
    }

    fn array(&mut self) -> Result<(), Unparsed> {
        if self.depth >= MAX_DEPTH {
            return Err(self.err(self.pos, "nesting depth limit exceeded"));
        }
        self.depth += 1;
        self.pos += 1;
        let res = self.array_body();
        self.depth -= 1;
        res
    }

    fn array_body(&mut self) -> Result<(), Unparsed> {
        loop {
            self.skip_ws_and_comments()?;
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(());
            }
            self.value()?;
            self.skip_ws_and_comments()?;
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(());
                }
                _ => return Err(self.err(self.pos, "expected `,` or `]` in array")),
            }
        }
    }

    fn string(&mut self, quote: u8) -> Result<(), Unparsed> {
        let start = self.pos;
        self.pos += 1;
        while let Some(ch) = self.bump_char() {
            if ch as u32 == quote as u32 {
                return Ok(());
            }
            if ch == '\\' {
                self.escape()?;
                continue;
            }
            if matches!(ch, '\n' | '\r') {
                return Err(self.err(start, "unterminated string"));
            }
            if !self.json5 && (ch as u32) < 0x20 {
                return Err(self.err(self.pos - ch.len_utf8(), "unescaped control character in string"));
            }
        }
        Err(self.err(start, "unterminated string"))
    }

    fn escape(&mut self) -> Result<(), Unparsed> {
        let at = self.pos;
        let Some(ch) = self.bump_char() else {
            return Err(self.err(at, "incomplete escape sequence"));
        };
        if !self.json5 {
            return match ch {
                '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' => Ok(()),
                'u' => self.hex_digits(4),
                _ => Err(self.err(at, "invalid escape sequence")),
            };
        }
        match ch {
            '\r' => {
                if self.peek() == Some(b'\n') {
                    self.pos += 1;
                }
                Ok(())
            }
            '\n' | '\u{2028}' | '\u{2029}' => Ok(()),
            'u' => self.hex_digits(4),
            'x' => self.hex_digits(2),
            '0' => {
                if self.peek().is_some_and(|b| b.is_ascii_digit()) {
                    Err(self.err(at, "octal escape not allowed in JSON5"))
                } else {
                    Ok(())
                }
            }
            '1'..='9' => Err(self.err(at, "numeric escape not allowed in JSON5")),
            _ => Ok(()),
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

    fn number(&mut self) -> Result<(), Unparsed> {
        let start = self.pos;
        if self.peek() == Some(b'-') || (self.json5 && self.peek() == Some(b'+')) {
            self.pos += 1;
        }
        if self.json5 && (self.eat_word("Infinity") || self.eat_word("NaN")) {
            return Ok(());
        }
        if self.json5 && (self.rest().starts_with("0x") || self.rest().starts_with("0X")) {
            self.pos += 2;
            let digits_start = self.pos;
            while self.peek().is_some_and(|b| b.is_ascii_hexdigit()) {
                self.pos += 1;
            }
            if self.pos == digits_start {
                return Err(self.err(start, "expected hex digits after 0x"));
            }
            return Ok(());
        }
        let mut has_int = false;
        match self.peek() {
            Some(b'0') => {
                has_int = true;
                self.pos += 1;
                if self.peek().is_some_and(|b| b.is_ascii_digit()) {
                    return Err(self.err(start, "leading zero in number"));
                }
            }
            Some(b'1'..=b'9') => {
                has_int = true;
                while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
            Some(b'.') if self.json5 => {}
            _ => return Err(self.err(start, "invalid number")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == frac_start && (!self.json5 || !has_int) {
                return Err(self.err(start, "expected digits after decimal point"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(self.err(start, "expected exponent digits"));
            }
        }
        Ok(())
    }
}

fn is_ident_start(ch: char) -> bool {
    ch == '$' || ch == '_' || ch.is_alphabetic()
}

fn is_ident_part(ch: char) -> bool {
    ch == '$' || ch == '_' || ch.is_alphanumeric()
}
