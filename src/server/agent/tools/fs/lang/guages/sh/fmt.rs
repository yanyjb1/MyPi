// Shell syntax gate (`sh -n` / `bash -n` / `zsh -n`) and commit-time formatter (`shfmt`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::outline::dialect;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: checks whether one shell text parses under its shebang dialect without rewriting it.
pub(crate) fn parse(text: &str, _path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, stop))
}

// Commit-time formatter: sets a shell text with `shfmt` under its dialect, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("shfmt")?);
    cmd.args(["--language-dialect", dialect(text).shfmt(), "-"]);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program(dialect(text).interpreter()) else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.arg("-n");
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err)),
        Err(_) => Outcome::Parsed,
    }
}

// Shell stderr cut to the line and message a model can act on (`bash: line 3: ...`).
fn parse_stderr(stderr: &str) -> Unparsed {
    let mut line: Option<usize> = None;
    let mut message: Option<String> = None;
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if line.is_none()
            && let Some((_, number, _)) = spot(trimmed)
        {
            line = Some(number);
        }
        let said = match trimmed.split_once(": ") {
            Some((before, after)) if spot(before).is_some() => after.trim(),
            _ => continue,
        };
        if said.starts_with('`') || said.starts_with('\'') {
            continue;
        }
        if !said.is_empty() {
            message = Some(said.to_string());
            break;
        }
    }
    Unparsed {
        line,
        column: None,
        message: message.unwrap_or_else(|| "the shell refused the text".to_string()),
    }
}

fn spot(text: &str) -> Option<(String, usize, String)> {
    let (before, after) = text.split_once("line ")?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let rest = after[digits.len()..].to_string();
    Some((before.trim().to_string(), digits.parse().ok()?, rest))
}
