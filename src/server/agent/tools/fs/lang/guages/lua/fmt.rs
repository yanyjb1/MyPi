// Lua syntax gate (`stylua`) and commit-time formatter (`stylua`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: judges whether one Lua text parses under stylua without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, path, stop))
}

// Commit-time formatter: sets a Lua text with `stylua`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("stylua")?);
    cmd.arg("-")
        .arg("--search-parent-directories")
        .arg("--stdin-filepath")
        .arg(path);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("stylua") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.arg("-")
        .arg("--search-parent-directories")
        .arg("--stdin-filepath")
        .arg(path);
    let ran = match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) => ran,
        Err(_) => return Outcome::Parsed,
    };
    if ran.stopped {
        return Outcome::Stopped;
    }
    if ran.code == Some(0) {
        return Outcome::Parsed;
    }
    match broken(&ran.err) {
        Some(fault) => Outcome::Unparsed(fault),
        None => Outcome::Parsed,
    }
}

fn broken(err: &str) -> Option<Unparsed> {
    let said = err.lines().find(|line| line.contains("error parsing"))?;
    let message = said.trim().to_string();
    let (line, column) = spot(&message);
    Some(Unparsed {
        line,
        column,
        message,
    })
}

fn spot(said: &str) -> (Option<usize>, Option<usize>) {
    let Some(open) = said.find('(') else {
        return (None, None);
    };
    let head: String = said[open + 1..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ':')
        .collect();
    let mut parts = head.split(':');
    let line = parts.next().and_then(|n| n.parse().ok());
    let column = parts.next().and_then(|n| n.parse().ok());
    (line, column)
}
