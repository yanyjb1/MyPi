// PHP syntax gate (`php -l`) and optional commit-time formatter (`mago fmt --stdin-input`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: checks whether one PHP file parses via `php -l` without rewriting it.
pub(crate) fn parse(text: &str, _path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, stop))
}

// Commit-time formatter: formats PHP with Rust-based `mago` when available, else leaves the file untouched.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("mago")?);
    cmd.args(["fmt", "--stdin-input"]);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("php") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.arg("-l");
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_output(&ran.err, &ran.out)),
        Err(_) => Outcome::Parsed,
    }
}

// Parse `PHP Parse error:  syntax error, ... in Standard input code on line 4`.
pub(super) fn parse_output(stderr: &str, stdout: &str) -> Unparsed {
    for stream in [stderr, stdout] {
        for raw in stream.lines() {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with("Errors parsing ") {
                continue;
            }
            if let Some((msg, line)) = parse_error_line(trimmed) {
                return Unparsed {
                    line: Some(line),
                    column: None,
                    message: msg,
                };
            }
        }
    }
    Unparsed {
        line: None,
        column: None,
        message: "php -l refused the text".to_string(),
    }
}

pub(super) fn parse_error_line(trimmed: &str) -> Option<(String, usize)> {
    let body = trimmed
        .strip_prefix("PHP ")
        .unwrap_or(trimmed);
    let (_, after_colon) = body.split_once(':')?;
    let (msg_part, line_str) = after_colon.rsplit_once(" on line ")?;
    let line = line_str.trim().parse::<usize>().ok()?;
    let msg = msg_part
        .rsplit_once(" in ")
        .map_or(msg_part, |(head, _)| head)
        .trim()
        .to_string();
    (!msg.is_empty()).then_some((msg, line))
}
