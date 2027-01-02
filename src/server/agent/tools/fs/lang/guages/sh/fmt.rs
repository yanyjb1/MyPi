// Shell syntax gate (`sh -n` / `busybox sh -n` / `bash -n` / `zsh -n`) and commit-time formatter (`shfmt`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::outline::{Dialect, dialect};
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo<(u8, u64)> = ParseMemo::new();

// Dry-run syntax gate: checks whether one shell text parses under its dialect without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let d = dialect(path, text);
    MEMO.get_or((d as u8, hash_text(text)), || judge(d, text, stop))
}

// Commit-time formatter: sets a shell text with `shfmt` under its dialect, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("shfmt")?);
    cmd.args(["--language-dialect", dialect(path, text).shfmt(), "-"]);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(d: Dialect, text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(cmd) = syntax_command(d) else {
        return Outcome::Parsed;
    };
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err)),
        Err(_) => Outcome::Parsed,
    }
}

fn syntax_command(d: Dialect) -> Option<Command> {
    if let Some(bin) = gate::program(d.interpreter()) {
        let mut cmd = Command::new(bin);
        cmd.arg("-n");
        return Some(cmd);
    }
    if d == Dialect::Sh
        && let Some(bin) = gate::program("busybox")
    {
        let mut cmd = Command::new(bin);
        cmd.args(["sh", "-n"]);
        return Some(cmd);
    }
    None
}

// Shell stderr cut to the line and message a model can act on (`bash: line 3: ...` or `sh: syntax error: ...`).
fn parse_stderr(stderr: &str) -> Unparsed {
    let mut line: Option<usize> = None;
    let mut message: Option<String> = None;
    let mut fallback: Option<String> = None;
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if fallback.is_none() {
            let cleaned = trimmed
                .split_once(": ")
                .map_or(trimmed, |(_, after)| after.trim());
            if !cleaned.is_empty() {
                fallback = Some(cleaned.to_string());
            }
        }
        if line.is_none()
            && let Some(number) = spot(trimmed)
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
        message: message
            .or(fallback)
            .unwrap_or_else(|| "the shell refused the text".to_string()),
    }
}

fn spot(text: &str) -> Option<usize> {
    let (_, after) = text.split_once("line ")?;
    let end = after
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len());
    (end > 0).then(|| after[..end].parse().ok()).flatten()
}
