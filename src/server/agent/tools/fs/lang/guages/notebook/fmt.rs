// Notebook syntax gate (`ruff format`) and commit-time formatter (`ruff format`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::outline;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: checks whether one notebook parses under ruff without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, path, stop))
}

// Commit-time formatter: sets a notebook with `ruff format`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("ruff")?);
    cmd.args(["format", "--stdin-filename"]).arg(path).arg("-");
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    if let Err(err) = serde_json::from_str::<serde_json::Value>(text) {
        return Outcome::Unparsed(Unparsed {
            line: Some(err.line()),
            column: Some(err.column()),
            message: err.to_string(),
        });
    }
    let Some(bin) = gate::program("ruff") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.args(["format", "--stdin-filename"]).arg(path).arg("-");
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err, path, text)),
        Err(_) => Outcome::Parsed,
    }
}

fn parse_stderr(stderr: &str, path: &Path, text: &str) -> Unparsed {
    let cells = outline::cells(text);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut message: Option<String> = None;
    let mut line = None;
    let mut named = None;
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        let trimmed = trimmed
            .strip_prefix("[stderr]")
            .map_or(trimmed, str::trim_start);
        if line.is_none()
            && let Some((word, at, rest)) = position(trimmed, &name, &cells)
        {
            line = Some(at);
            named = Some(word);
            if message.is_none() {
                message = Some(rest.trim_end_matches(':').trim().to_string());
            }
            continue;
        }
        if message.is_some() {
            continue;
        }
        let said = trimmed.strip_prefix("error: ").or_else(|| {
            trimmed
                .strip_prefix("error[")
                .and_then(|rest| rest.split_once("]: ").map(|(_, tail)| tail))
        });
        if let Some(said) = said {
            message = Some(said.trim_end_matches(':').trim().to_string());
        }
    }
    let message = message.unwrap_or_else(|| "ruff refused the text".to_string());
    Unparsed {
        line,
        column: None,
        message: match named {
            Some(word) => format!("{word}: {message}"),
            None => message,
        },
    }
}

fn position<'a>(
    said: &'a str,
    name: &str,
    cells: &[outline::Cell],
) -> Option<(String, usize, &'a str)> {
    let after = said.split_once(name)?.1;
    let (cell, row, rest) = numbers(after)?;
    let found = cells.iter().find(|one| one.index == cell)?;
    let word = format!("cell {} ({})", found.index, found.kind);
    Some((word, outline::place(found, row), rest))
}

fn numbers(after: &str) -> Option<(usize, usize, &str)> {
    let (cell, rest) = after.strip_prefix(':')?.split_once(':')?;
    let (row, rest) = rest.split_once(':')?;
    let (_column, rest) = rest.split_once(':')?;
    Some((cell.parse().ok()?, row.parse().ok()?, rest))
}
