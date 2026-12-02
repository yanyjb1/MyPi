// The PowerShell parser: the language's own Parser::ParseInput over the text, asked for its verdict alone. It judges a text and never rewrites it.

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

// The script that parses whatever arrives on stdin: its errors leave as one compressed JSON array, and its tree is thrown away unread.
const PARSE: &str = "$t=$null; $e=$null\n\
[void][System.Management.Automation.Language.Parser]::ParseInput([Console]::In.ReadToEnd(), [ref]$t, [ref]$e)\n\
$o = @($e | Select-Object @{n='Line';e={$_.Extent.StartLineNumber}}, @{n='Column';e={$_.Extent.StartColumnNumber}}, @{n='Message';e={$_.Message}})\n\
ConvertTo-Json -InputObject $o -Depth 3 -Compress";

// How many verdicts this process remembers.
const CACHE: usize = 32;

// Whether one text parses. A verdict the parser reached is remembered; a missing pwsh says nothing about the text and must not outlive the moment.
pub(crate) fn format(text: &str, _path: &Path, stop: &Arc<Stop>) -> Outcome {
    let key = hash(text);
    if let Some(hit) = remembered(key) {
        return hit;
    }
    let outcome = judge(text, stop);
    if matches!(outcome, Outcome::Parsed | Outcome::Unparsed(_)) {
        remember(key, &outcome);
    }
    outcome
}

// One parser round trip, the text handed down its stdin. What the parser built is thrown away: only its errors are read.
fn judge(text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = program("pwsh") else {
        // No parser to ask is no verdict against the text.
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(&bin);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", PARSE]);
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) => match reported(&ran.out) {
            Some(fault) => Outcome::Unparsed(fault),
            None => Outcome::Parsed,
        },
        Err(_) => Outcome::Parsed,
    }
}

// The first parse error in the report's own JSON, or `None` when the text parsed or the report could not be read.
fn reported(out: &str) -> Option<Unparsed> {
    let report = serde_json::from_str::<serde_json::Value>(out.trim()).ok()?;
    let first = report.as_array()?.first()?.clone();
    let line = first
        .get("Line")
        .and_then(serde_json::Value::as_u64)
        .map(|n| n as usize);
    let column = first
        .get("Column")
        .and_then(serde_json::Value::as_u64)
        .map(|n| n as usize);
    let message = first
        .get("Message")
        .and_then(|m| m.as_str())
        .unwrap_or("PowerShell refused the text")
        .trim()
        .to_string();
    Some(Unparsed {
        line,
        column,
        message,
    })
}

// The verdicts this process has already reached, oldest first.
static MEMO: LazyLock<Mutex<Vec<(u64, Outcome)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn remembered(key: u64) -> Option<Outcome> {
    lock(&MEMO)
        .iter()
        .find(|(held, _)| *held == key)
        .map(|(_, outcome)| outcome.clone())
}

fn remember(key: u64, outcome: &Outcome) {
    let mut held = lock(&MEMO);
    while held.len() >= CACHE {
        held.remove(0);
    }
    held.push((key, outcome.clone()));
}

// A lock that survives a panicking holder: the state behind it is a cache, never a promise.
fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// A text's content hash.
fn hash(text: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}
