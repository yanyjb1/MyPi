// Shared atomic command types and balanced delimiter helpers used by the POSIX and PowerShell splitters.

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
            Kind::Bash | Kind::Zsh | Kind::Niu => Dialect::Posix,
        }
    }

    pub(crate) fn case_insensitive(self) -> bool {
        matches!(self, Dialect::Pwsh)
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
                i += 2;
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
                i += 2;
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
