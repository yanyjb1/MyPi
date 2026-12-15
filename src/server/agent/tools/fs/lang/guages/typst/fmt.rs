// The Typst parser (pure-text balance gate) and commit-time formatter (`typstyle`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

// Commit-time formatter: sets a Typst text with `typstyle`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let cmd = Command::new(gate::program("typstyle")?);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

// A fence still open: its run of backticks and the line it opened on.
struct Fence {
    run: usize,
    line: usize,
}

// Whether one text closes every fence, inline raw run and math span it opens. A code string, a line comment and a closed block comment shield what they hold, so a `$` or a backtick inside them is no break; variables and imports are never judged.
pub(crate) fn parse(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    let mut line = 1usize;
    let mut fence: Option<Fence> = None;
    let mut math: Option<usize> = None;
    let mut at_start = true;
    while i < n {
        let ch = text[i..].chars().next().expect("a char at the cursor");
        if let Some(open) = &fence {
            if ch == '\n' {
                line += 1;
                at_start = true;
                i += 1;
                continue;
            }
            if at_start && closes_here(bytes, i, open.run) {
                fence = None;
                let j = skip_blank(bytes, i);
                i = j + run_at(bytes, j);
                at_start = false;
                continue;
            }
            at_start = false;
            i += ch.len_utf8();
            continue;
        }
        if math.is_some() {
            if ch == '\n' {
                line += 1;
                i += 1;
                continue;
            }
            if ch == '\\' {
                i = past_escape(text, i);
                continue;
            }
            if ch == '$' {
                math = None;
                i += 1;
                continue;
            }
            i += ch.len_utf8();
            continue;
        }
        if ch == '\n' {
            line += 1;
            at_start = true;
            i += 1;
            continue;
        }
        if at_start {
            at_start = false;
            let j = skip_blank(bytes, i);
            let run = run_at(bytes, j);
            if run >= 3 {
                fence = Some(Fence { run, line });
                i = j + run;
                continue;
            }
        }
        if ch == '\\' {
            i = past_escape(text, i);
            continue;
        }
        if ch == '`' {
            let run = run_at(bytes, i);
            i += run;
            if !raw_closes(bytes, &mut i, run) {
                return unclosed("unclosed raw text", line);
            }
            continue;
        }
        if ch == '"' {
            i = past_string(text, i);
            continue;
        }
        if ch == '/' && bytes.get(i + 1) == Some(&b'/') {
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && bytes.get(i + 1) == Some(&b'*') {
            match text[i + 2..].find("*/") {
                Some(at) => {
                    let end = i + 2 + at + 2;
                    line += text[i..end].matches('\n').count();
                    i = end;
                    continue;
                }
                // Typst tolerates an unterminated block comment, so this gate does too.
                None => return Outcome::Parsed,
            }
        }
        if ch == '$' {
            math = Some(line);
            i += 1;
            continue;
        }
        i += ch.len_utf8();
    }
    if let Some(open) = fence {
        return unclosed("unclosed raw text", open.line);
    }
    if let Some(started) = math {
        return unclosed("unclosed delimiter", started);
    }
    Outcome::Parsed
}

// The byte just past leading spaces and tabs from `at`.
fn skip_blank(bytes: &[u8], at: usize) -> usize {
    let mut j = at;
    while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
        j += 1;
    }
    j
}

// How many backticks run from `at`.
fn run_at(bytes: &[u8], at: usize) -> usize {
    let mut run = 0;
    while bytes.get(at + run) == Some(&b'`') {
        run += 1;
    }
    run
}

// Whether the line at `at` is a fence closing one opened with `run` backticks: that many leading marks, and nothing after them.
fn closes_here(bytes: &[u8], at: usize, run: usize) -> bool {
    let j = skip_blank(bytes, at);
    let marks = run_at(bytes, j);
    if marks < run {
        return false;
    }
    let mut m = j + marks;
    while m < bytes.len() && (bytes[m] == b' ' || bytes[m] == b'\t') {
        m += 1;
    }
    m >= bytes.len() || bytes[m] == b'\n'
}

// Step `at` past an inline raw run's body to its closing run of `run` backticks; true when it closes before the line ends.
fn raw_closes(bytes: &[u8], at: &mut usize, run: usize) -> bool {
    while *at < bytes.len() && bytes[*at] != b'\n' {
        if bytes[*at] == b'`' {
            let found = run_at(bytes, *at);
            *at += found;
            if found >= run {
                return true;
            }
            continue;
        }
        *at += 1;
    }
    false
}

// Step past a `"` string on one line: a backslash escapes the next char, and an unpaired quote simply ends at the line, as markup reads it.
fn past_string(text: &str, at: usize) -> usize {
    let mut i = at + 1;
    let n = text.len();
    while i < n {
        match text[i..].chars().next().expect("a string char") {
            '\\' => i = past_escape(text, i),
            '"' => return i + 1,
            '\n' => return i,
            other => i += other.len_utf8(),
        }
    }
    i
}

// Step past a backslash and the one char it escapes; a backslash before a newline escapes nothing.
fn past_escape(text: &str, at: usize) -> usize {
    let mut i = at + 1;
    if i < text.len() {
        let next = text[i..].chars().next().expect("an escaped char");
        if next != '\n' {
            i += next.len_utf8();
        }
    }
    i
}

// One unclosed construct as the refusal a batch reads.
fn unclosed(message: &str, line: usize) -> Outcome {
    Outcome::Unparsed(Unparsed {
        line: Some(line),
        column: Some(1),
        message: message.to_string(),
    })
}
