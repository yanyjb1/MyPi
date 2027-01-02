// Ruby syntax gate (`ruby -c -`) and optional commit-time formatter (`rubocop`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: checks whether one Ruby file parses via `ruby -c -` without executing it.
pub(crate) fn parse(text: &str, _path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, stop))
}

// Commit-time formatter: runs `rubocop --autocorrect --stdin` when installed, else leaves the file untouched.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("rubocop")?);
    cmd.args(["--autocorrect", "--stderr", "--stdin"]).arg(path);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    if !matches!(ran.code, Some(0 | 1)) {
        return None;
    }
    // RuboCop separates its summary from corrected source with `====================\n`.
    let (_, body) = ran.out.split_once("====================\n")?;
    Some(body.to_string())
}

fn judge(text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("ruby") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.args(["-c", "-"]);
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err)),
        Err(_) => Outcome::Parsed,
    }
}

// Parse Ruby 3.x (`-:4: syntax error, ...`) and Ruby 4.x Prism (`...: -:4: syntax errors found` + `| ^~~ detail`).
pub(super) fn parse_stderr(stderr: &str) -> Unparsed {
    let mut line: Option<usize> = None;
    let mut header_msg: Option<String> = None;
    let mut prism_detail: Option<String> = None;

    for raw in stderr.lines() {
        let trimmed = raw.trim();
        if line.is_none()
            && let Some((num, rest)) = extract_line(trimmed)
        {
            line = Some(num);
            if !rest.is_empty() {
                header_msg = Some(rest.to_string());
            }
            continue;
        }
        if prism_detail.is_none()
            && let Some((_, tail)) = trimmed.split_once('^')
        {
            let detail = tail.trim_start_matches('~').trim();
            if !detail.is_empty() {
                prism_detail = Some(detail.to_string());
            }
        }
    }

    Unparsed {
        line,
        column: None,
        message: prism_detail
            .or(header_msg)
            .unwrap_or_else(|| "ruby -c refused the text".to_string()),
    }
}

pub(super) fn extract_line(trimmed: &str) -> Option<(usize, &str)> {
    // Match `... -:4: msg` or `path.rb:4: msg`.
    let bytes = trimmed.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] != b':' {
            continue;
        }
        let after = &trimmed[i + 1..];
        let digits_len = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits_len == 0 {
            continue;
        }
        if after.as_bytes().get(digits_len) == Some(&b':')
            && let Ok(num) = after[..digits_len].parse::<usize>()
        {
            let rest = after[digits_len + 1..].trim();
            return Some((num, rest));
        }
    }
    None
}
