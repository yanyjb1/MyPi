// The Zig staining: comments, multiline strings, strings, builtins, keywords, primitive/named types, numbers, and operators.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

const KEYWORDS: &[&str] = &[
    "addrspace",
    "align",
    "allowzero",
    "and",
    "asm",
    "async",
    "await",
    "break",
    "callconv",
    "catch",
    "comptime",
    "const",
    "continue",
    "defer",
    "else",
    "enum",
    "errdefer",
    "error",
    "export",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "inline",
    "linksection",
    "noalias",
    "noinline",
    "nosuspend",
    "null",
    "opaque",
    "or",
    "orelse",
    "packed",
    "pub",
    "resume",
    "return",
    "struct",
    "suspend",
    "switch",
    "test",
    "threadlocal",
    "true",
    "try",
    "undefined",
    "union",
    "unreachable",
    "usingnamespace",
    "var",
    "volatile",
    "while",
];

const BUILTIN_TYPES: &[&str] = &[
    "anyerror",
    "anyframe",
    "anyopaque",
    "anytype",
    "bool",
    "c_char",
    "c_int",
    "c_long",
    "c_longdouble",
    "c_longlong",
    "c_short",
    "c_uint",
    "c_ulong",
    "c_ulonglong",
    "c_ushort",
    "comptime_float",
    "comptime_int",
    "f128",
    "f16",
    "f32",
    "f64",
    "f80",
    "isize",
    "noreturn",
    "type",
    "usize",
    "void",
];

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out: Vec<Stained> = Vec::new();
    for (line, raw) in (1usize..).zip(text.lines()) {
        let mut at = 0usize;
        let mut col = 0usize;
        while at < raw.len() {
            let bytes = &raw.as_bytes()[at..];
            if bytes.starts_with(b"//") {
                let w: usize = raw[at..].chars().map(char::len_utf16).sum();
                out.push(Stained {
                    line,
                    from: col,
                    to: col + w,
                    ink: Ink::Comment,
                });
                break;
            }
            if bytes.starts_with(b"\\\\") {
                let w: usize = raw[at..].chars().map(char::len_utf16).sum();
                out.push(Stained {
                    line,
                    from: col,
                    to: col + w,
                    ink: Ink::String,
                });
                break;
            }

            let ch = raw[at..].chars().next().unwrap();
            if ch == '"' || ch == '\'' {
                let quote = ch;
                let from = col;
                at += 1;
                col += 1;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if c == '\\' {
                        at += 1;
                        col += 1;
                        if at < raw.len() {
                            let next = raw[at..].chars().next().unwrap();
                            at += next.len_utf8();
                            col += next.len_utf16();
                        }
                        continue;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                    if c == quote {
                        break;
                    }
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::String,
                });
            } else if ch == '@' {
                let from = col;
                at += 1;
                col += 1;
                if raw[at..].starts_with('"') {
                    at += 1;
                    col += 1;
                    while at < raw.len() {
                        let c = raw[at..].chars().next().unwrap();
                        at += c.len_utf8();
                        col += c.len_utf16();
                        if c == '"' {
                            break;
                        }
                    }
                } else {
                    while at < raw.len() {
                        let c = raw[at..].chars().next().unwrap();
                        if !(c.is_ascii_alphanumeric() || c == '_') {
                            break;
                        }
                        at += c.len_utf8();
                        col += c.len_utf16();
                    }
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Function,
                });
            } else if ch.is_ascii_digit() {
                let from = col;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.')) {
                        break;
                    }
                    if c == '.' && raw.as_bytes().get(at + 1) == Some(&b'.') {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Number,
                });
            } else if ch.is_ascii_alphabetic() || ch == '_' {
                let from = col;
                let start = at;
                while at < raw.len() {
                    let c = raw[at..].chars().next().unwrap();
                    if !(c.is_ascii_alphanumeric() || c == '_') {
                        break;
                    }
                    at += c.len_utf8();
                    col += c.len_utf16();
                }
                let word = &raw[start..at];
                let ink = if KEYWORDS.contains(&word) {
                    Some(Ink::Keyword)
                } else if is_primitive_type(word) {
                    Some(Ink::Type)
                } else if raw[at..].starts_with('(') {
                    Some(Ink::Function)
                } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    Some(Ink::Type)
                } else {
                    None
                };
                if let Some(ink) = ink {
                    out.push(Stained {
                        line,
                        from,
                        to: col,
                        ink,
                    });
                }
            } else if "{}[](),;:.".contains(ch) {
                let from = col;
                at += ch.len_utf8();
                col += ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Punctuation,
                });
            } else if "+-*/%=!<>&|^~?".contains(ch) {
                let from = col;
                at += ch.len_utf8();
                col += ch.len_utf16();
                out.push(Stained {
                    line,
                    from,
                    to: col,
                    ink: Ink::Operator,
                });
            } else {
                at += ch.len_utf8();
                col += ch.len_utf16();
            }
        }
    }
    out
}

fn is_primitive_type(word: &str) -> bool {
    if BUILTIN_TYPES.contains(&word) {
        return true;
    }
    if let Some(rest) = word.strip_prefix('u').or_else(|| word.strip_prefix('i'))
        && !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_digit())
    {
        return true;
    }
    false
}
