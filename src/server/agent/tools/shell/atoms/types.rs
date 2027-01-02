// Shared atomic command types and balanced delimiter helpers used by the POSIX and PowerShell splitters.

use std::path::Path;

use crate::platform::shell::{Kind, Shell};

use super::{posix, pwsh};

// Which shell syntax governs a command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dialect {
    Posix,
    Pwsh,
}

impl Dialect {
    pub(crate) fn of(shell: &Shell) -> Self {
        match shell.kind() {
            Kind::Pwsh => Dialect::Pwsh,
            Kind::Bash | Kind::Zsh | Kind::Sh | Kind::Busybox | Kind::Niu => Dialect::Posix,
        }
    }

    pub(crate) fn case_insensitive(self) -> bool {
        matches!(self, Dialect::Pwsh)
    }

    pub(crate) fn pseudo_path(self) -> &'static Path {
        match self {
            Dialect::Pwsh => Path::new("command.ps1"),
            Dialect::Posix => Path::new("command.sh"),
        }
    }
}

// One executable simple command extracted from a compound command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Atom {
    // Unquoted command and arguments in order.
    pub words: Vec<String>,
    // Output redirection targets (`>`, `>>`, `2>`, `&>`).
    pub redirects: Vec<String>,
    // Whether this command sits on the receiving side of a pipe.
    pub piped_in: bool,
    // Whether this command feeds into a pipe.
    pub piped_out: bool,
    // Whether this command carries a POSIX heredoc (`<<`/`<<-`) or PowerShell here-string (`@"..."@`/`@'...'@`).
    pub has_heredoc: bool,
}

// Maximum nesting depth for recursive subcommand / `-c` / `eval` extraction.
pub(super) const MAX_DEPTH: u8 = 8;

// Incremental builder shared by POSIX and PowerShell splitters to avoid duplicating word/atom state machines.
#[derive(Default)]
pub(super) struct AtomBuilder {
    pub(super) word: String,
    pub(super) in_word: bool,
    pub(super) words: Vec<String>,
    pub(super) redirects: Vec<String>,
    pub(super) expect_redir: Option<bool>,
    pub(super) piped_in: bool,
    pub(super) has_heredoc: bool,
}

impl AtomBuilder {
    pub(super) fn push(&mut self, ch: char) {
        self.in_word = true;
        self.word.push(ch);
    }

    pub(super) fn push_str(&mut self, text: &str) {
        self.in_word = true;
        self.word.push_str(text);
    }

    pub(super) fn clear_word(&mut self) {
        self.word.clear();
        self.in_word = false;
    }

    pub(super) fn flush_word(&mut self) {
        if !self.in_word {
            return;
        }
        let taken = std::mem::take(&mut self.word);
        self.in_word = false;
        if let Some(is_out) = self.expect_redir.take() {
            if is_out {
                self.redirects.push(taken);
            }
            return;
        }
        self.words.push(taken);
    }

    pub(super) fn flush_atom(
        &mut self,
        piped_out: bool,
        out: &mut Vec<Atom>,
        strip: impl FnOnce(&mut Vec<String>),
    ) {
        self.flush_word();
        strip(&mut self.words);
        let heredoc = std::mem::take(&mut self.has_heredoc);
        if !self.words.is_empty() || !self.redirects.is_empty() || heredoc {
            out.push(Atom {
                words: std::mem::take(&mut self.words),
                redirects: std::mem::take(&mut self.redirects),
                piped_in: self.piped_in,
                piped_out,
                has_heredoc: heredoc,
            });
        }
        self.piped_in = piped_out;
    }
}

// Split one command line into every atomic command it would run, including nested command substitutions.
pub(crate) fn parse(command: &str, dialect: Dialect) -> Vec<Atom> {
    let mut out = Vec::new();
    match dialect {
        Dialect::Posix => posix::parse(command, 0, &mut out),
        Dialect::Pwsh => pwsh::parse(command, 0, &mut out),
    }
    out
}

// Extract balanced `(...)` starting at `open` (which points to `(`), respecting quotes.
pub(super) fn take_balanced_paren(src: &str, open: usize) -> (String, usize) {
    let bytes = src.as_bytes();
    let mut i = open + 1;
    let mut depth = 1usize;
    let mut quote: Option<u8> = None;
    let start = i;
    while i < bytes.len() && depth > 0 {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && q == b'"' && i + 1 < bytes.len() {
                let next = src[i + 1..].chars().next().unwrap();
                i += 1 + next.len_utf8();
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'\\' if i + 1 < bytes.len() => {
                let next = src[i + 1..].chars().next().unwrap();
                i += 1 + next.len_utf8();
                continue;
            }
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return (src[start..i].to_string(), i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    (src[start..i].to_string(), i)
}

// Extract `` `...` `` starting at `open` (which points to `` ` ``).
pub(super) fn take_backtick(src: &str, open: usize) -> (String, usize) {
    let bytes = src.as_bytes();
    let mut i = open + 1;
    let mut body = String::new();
    while i < bytes.len() {
        let c = src[i..].chars().next().unwrap();
        if c == '`' {
            return (body, i + 1);
        }
        if c == '\\' && i + 1 < bytes.len() {
            let next = src[i + 1..].chars().next().unwrap();
            if matches!(next, '`' | '\\' | '$') {
                body.push(next);
                i += 1 + next.len_utf8();
                continue;
            }
        }
        body.push(c);
        i += c.len_utf8();
    }
    (body, i)
}

// Scan an unquoted body (heredoc / here-string) for `$(...)` and optionally `` `...` `` substitutions.
pub(super) fn extract_subs(text: &str, backticks: bool, subs: &mut Vec<String>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && text[i + 1..].starts_with('(') {
            let (body, end) = take_balanced_paren(text, i + 1);
            subs.push(body);
            i = end;
        } else if backticks && bytes[i] == b'`' {
            let (body, end) = take_backtick(text, i);
            subs.push(body);
            i = end;
        } else {
            i += text[i..].chars().next().unwrap().len_utf8();
        }
    }
}
