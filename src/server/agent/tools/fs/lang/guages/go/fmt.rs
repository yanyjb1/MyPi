// Go syntax gate (`gofmt -e`) and commit-time formatter (`gofmt`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: checks whether one Go text parses without rewriting it.
pub(crate) fn parse(text: &str, _path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, stop))
}

// Commit-time formatter: sets a Go text with `gofmt`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let cmd = Command::new(gate::program("gofmt")?);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("gofmt") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.arg("-e");
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err)),
        Err(_) => Outcome::Parsed,
    }
}

fn parse_stderr(stderr: &str) -> Unparsed {
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        let Some((_, rest)) = trimmed.split_once(':') else {
            continue;
        };
        let Some((line, said)) = rest.split_once(':') else {
            continue;
        };
        let Ok(line) = line.trim().parse::<usize>() else {
            continue;
        };
        let column = said
            .split_once(':')
            .and_then(|(col, _)| col.trim().parse::<usize>().ok());
        let message = rest
            .split_once(": ")
            .map_or(trimmed, |(_, tail)| tail)
            .trim()
            .to_string();
        return Unparsed {
            line: Some(line),
            column,
            message: if message.is_empty() {
                format!("gofmt refused the text: {said}")
            } else {
                message
            },
        };
    }
    Unparsed {
        line: None,
        column: None,
        message: "gofmt refused the text".to_string(),
    }
}
