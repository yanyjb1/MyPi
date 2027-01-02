// Zig syntax gate (`zig ast-check`) and commit-time formatter (`zig fmt --stdin`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: checks whether one Zig text parses without rewriting it.
pub(crate) fn parse(text: &str, _path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, stop))
}

// Commit-time formatter: sets a Zig text with `zig fmt --stdin`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("zig")?);
    cmd.args(["fmt", "--stdin"]);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("zig") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.args(["ast-check", "--color", "off"]);
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err)),
        Err(_) => Outcome::Parsed,
    }
}

// Parse `<stdin>:line:col: error: message` from `zig ast-check` stderr.
fn parse_stderr(stderr: &str) -> Unparsed {
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        let Some((_, rest)) = trimmed.split_once(':') else {
            continue;
        };
        let Some((line_str, after_line)) = rest.split_once(':') else {
            continue;
        };
        let Ok(line) = line_str.trim().parse::<usize>() else {
            continue;
        };
        let (column, tail) = match after_line.split_once(':') {
            Some((col_str, more)) => (col_str.trim().parse::<usize>().ok(), more.trim()),
            None => (None, after_line.trim()),
        };
        let message = tail
            .strip_prefix("error:")
            .map_or(tail, str::trim)
            .to_string();
        return Unparsed {
            line: Some(line),
            column,
            message: if message.is_empty() {
                "zig ast-check refused the text".to_string()
            } else {
                message
            },
        };
    }
    Unparsed {
        line: None,
        column: None,
        message: "zig ast-check refused the text".to_string(),
    }
}
