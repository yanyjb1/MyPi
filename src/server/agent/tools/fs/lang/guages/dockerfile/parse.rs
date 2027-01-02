// Zero-dependency Dockerfile syntax gate: checks instruction names, `FROM` ordering, exec-form JSON arrays, quotes, and heredocs.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

const INSTRUCTIONS: &[&str] = &[
    "ADD",
    "ARG",
    "CMD",
    "COPY",
    "ENTRYPOINT",
    "ENV",
    "EXPOSE",
    "FROM",
    "HEALTHCHECK",
    "LABEL",
    "MAINTAINER",
    "ONBUILD",
    "RUN",
    "SHELL",
    "STOPSIGNAL",
    "USER",
    "VOLUME",
    "WORKDIR",
];

// Whether one Dockerfile passes the built-in syntax gate.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

// Read the `# escape=<char>` parser directive from leading comment lines; defaults to `\`.
pub(crate) fn detect_escape(lines: &[&str]) -> char {
    for line in lines {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix('#') else {
            break;
        };
        let rest = rest.trim();
        let Some((k, v)) = rest.split_once('=') else {
            break;
        };
        if k.trim().eq_ignore_ascii_case("escape") {
            let v = v.trim();
            if v == "`" {
                return '`';
            }
            if v == "\\" {
                return '\\';
            }
        }
    }
    '\\'
}

// Strip a trailing escape continuation from one line, returning the head if continued.
pub(crate) fn strip_continuation(line: &str, esc: char) -> Option<&str> {
    let trimmed = line.trim_end_matches([' ', '\t', '\r']);
    trimmed.strip_suffix(esc)
}

// Extract `(delimiter, strip_leading_tabs)` pairs for BuildKit heredocs (`<<EOF`, `<<-EOF`, `<<'EOF'`, `<<"EOF"`).
pub(crate) fn heredoc_markers(line: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\'' && !in_double {
            in_single = !in_single;
            i += 1;
            continue;
        }
        if b == b'"' && !in_single {
            in_double = !in_double;
            i += 1;
            continue;
        }
        if !in_single && !in_double && bytes[i..].starts_with(b"<<") {
            if bytes.get(i + 2) == Some(&b'<') {
                i += 3;
                continue;
            }
            let mut j = i + 2;
            let strip_tabs = if bytes.get(j) == Some(&b'-') {
                j += 1;
                true
            } else {
                false
            };
            let rest = &line[j..];
            let (word, consumed) = if let Some(after) = rest.strip_prefix('\'') {
                match after.find('\'') {
                    Some(end) => (&after[..end], end + 2),
                    None => ("", 0),
                }
            } else if let Some(after) = rest.strip_prefix('"') {
                match after.find('"') {
                    Some(end) => (&after[..end], end + 2),
                    None => ("", 0),
                }
            } else {
                let end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                    .unwrap_or(rest.len());
                (&rest[..end], end)
            };
            if !word.is_empty() && word.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') {
                out.push((word.to_string(), strip_tabs));
                i = j + consumed;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn judge(text: &str) -> Outcome {
    let lines: Vec<&str> = text.lines().collect();
    let esc = detect_escape(&lines);
    let mut saw_from = false;
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }

        let start = i;
        let mut combined = String::new();
        let mut heredocs: Vec<(String, bool)> = Vec::new();
        let mut end = start;
        loop {
            let cur = lines[end];
            if end > start && cur.trim().starts_with('#') {
                if end + 1 >= lines.len() {
                    break;
                }
                end += 1;
                continue;
            }
            if let Some(head) = strip_continuation(cur, esc) {
                heredocs.extend(heredoc_markers(head));
                combined.push_str(head);
                if end + 1 >= lines.len() {
                    break;
                }
                end += 1;
            } else {
                heredocs.extend(heredoc_markers(cur));
                combined.push_str(cur);
                break;
            }
        }

        let logical = combined.trim();
        let (kw, rest) = match logical.find(char::is_whitespace) {
            Some(at) => (&logical[..at], logical[at..].trim_start()),
            None => (logical, ""),
        };
        let upper = kw.to_ascii_uppercase();
        if !INSTRUCTIONS.contains(&upper.as_str()) {
            return fail(start + 1, format!("unknown Dockerfile instruction `{kw}`"));
        }
        if !saw_from {
            if upper == "FROM" {
                saw_from = true;
            } else if upper != "ARG" {
                return fail(
                    start + 1,
                    format!("`{upper}` appears before the first `FROM` instruction"),
                );
            }
        }
        if rest.is_empty() && heredocs.is_empty() {
            return fail(start + 1, format!("`{upper}` requires at least one argument"));
        }

        if matches!(
            upper.as_str(),
            "CMD" | "ENTRYPOINT" | "RUN" | "VOLUME" | "SHELL" | "COPY" | "ADD"
        ) && rest.starts_with('[')
            && heredocs.is_empty()
            && let Err(err) = serde_json::from_str::<Vec<String>>(rest)
        {
            return fail(start + 1, format!("invalid JSON exec-form array: {err}"));
        }

        for (marker, strip_tabs) in heredocs {
            let mut closed = false;
            while end + 1 < lines.len() {
                end += 1;
                let candidate = if strip_tabs {
                    lines[end].trim_start_matches('\t')
                } else {
                    lines[end]
                };
                if candidate.trim_end() == marker {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return fail(start + 1, format!("unterminated heredoc `<<{marker}`"));
            }
        }

        i = end + 1;
    }

    Outcome::Parsed
}

fn fail(line: usize, message: String) -> Outcome {
    Outcome::Unparsed(Unparsed {
        line: Some(line),
        column: Some(1),
        message,
    })
}
