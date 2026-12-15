// R syntax gate (`air format`) and commit-time formatter (`air format`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: checks whether one R text parses under `air` without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, path, stop))
}

// Commit-time formatter: sets an R text with `air format`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("air")?);
    cmd.args(["format", "--stdin-file-path"]).arg(path);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("air") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.args(["format", "--stdin-file-path"]).arg(path);
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err)),
        Err(_) => Outcome::Parsed,
    }
}

fn parse_stderr(stderr: &str) -> Unparsed {
    let mut message: Option<String> = None;
    let mut place = None;
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('━') {
            continue;
        }
        if place.is_none() {
            place = spot(trimmed);
        }
        if message.is_some() {
            continue;
        }
        let said = trimmed.strip_prefix('×').map(str::trim);
        if let Some(said) = said.filter(|said| !said.is_empty() && !said.starts_with("Found")) {
            message = Some(said.trim_end_matches(':').trim().to_string());
        }
    }
    Unparsed {
        line: place.map(|(line, _)| line),
        column: place.and_then(|(_, column)| column),
        message: message.unwrap_or_else(|| "air refused the text".to_string()),
    }
}

fn spot(said: &str) -> Option<(usize, Option<usize>)> {
    let bytes: Vec<char> = said.chars().collect();
    for at in 0..bytes.len() {
        if bytes[at] != ':' {
            continue;
        }
        let digits: String = bytes[at + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let after = at + 1 + digits.len();
        if digits.is_empty() || bytes.get(after) != Some(&':') {
            continue;
        }
        let Ok(line) = digits.parse::<usize>() else {
            continue;
        };
        let column: String = bytes[after + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        return Some((line, column.parse().ok()));
    }
    None
}
