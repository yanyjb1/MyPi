// The shell parser: `bash -n` or `zsh -n` under a deadline, asked for its verdict alone. It judges a text and never rewrites it.

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

// How long one parser round trip may take before its tree is killed.
const LIMIT: Duration = Duration::from_secs(5);

// How many verdicts this process remembers.
const CACHE: usize = 32;

// Whether one text parses. A verdict the shell reached is remembered; a timeout or a missing shell says nothing about the text and must not outlive the moment.
pub(crate) fn format(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let key = (shell(path), hash(text));
    if let Some(hit) = remembered(&key) {
        return hit;
    }
    let outcome = judge(text, path, stop);
    if matches!(outcome, Outcome::Parsed | Outcome::Unparsed(_)) {
        remember(key, &outcome);
    }
    outcome
}

// The shell a file is written for: a plain `.sh` is POSIX, `.zsh` has its own grammar, and every other suffix is read as bash.
fn shell(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("zsh") => "zsh",
        Some("sh") => "sh",
        _ => "bash",
    }
}

// One parser round trip, the text handed down its stdin. A shell never prints what it parsed, so its output is thrown away unread.
fn judge(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = program(shell(path)) else {
        // No parser to ask is no verdict against the text.
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.arg("-n");
    match gate::run(cmd, Some(text.as_bytes()), Some(LIMIT), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.timed_out => Outcome::Parsed,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse(&ran.err)),
        Err(_) => Outcome::Parsed,
    }
}

// A shell's stderr, cut to the line a model can act on. Every row it prints names itself as `bash: line 3:` or `a.sh: line 3:`.
fn parse(stderr: &str) -> Unparsed {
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
        // The complaint is the sentence after the position, and the row that repeats the offending text carries none.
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

// The `line 3` of one row, with what stood before it.
fn spot(text: &str) -> Option<(String, usize, String)> {
    let (before, after) = text.split_once("line ")?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let rest = after[digits.len()..].to_string();
    Some((before.trim().to_string(), digits.parse().ok()?, rest))
}

type Key = (&'static str, u64);

// The verdicts this process has already reached, oldest first.
static MEMO: LazyLock<Mutex<Vec<(Key, Outcome)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn remembered(key: &Key) -> Option<Outcome> {
    lock(&MEMO)
        .iter()
        .find(|(held, _)| held == key)
        .map(|(_, outcome)| outcome.clone())
}

fn remember(key: Key, outcome: &Outcome) {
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