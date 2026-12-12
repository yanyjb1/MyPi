// The SQL parser: sqruff judges whether a text parses, and its verdict reaches the gate. Only a real parse break stops a write; a lint finding is not a break.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::Loader;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

// How many verdicts this process remembers.
const CACHE: usize = 32;

// Whether one text parses. A verdict sqruff reached is remembered, keyed by the dialect and the text; a missing binary is no verdict against the text.
pub(crate) fn format(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let dialect = dialect(text, path);
    let key = hash(&format!("{}{text}", dialect.as_deref().unwrap_or_default()));
    if let Some(hit) = remembered(&key) {
        return hit;
    }
    let outcome = judge(text, path, &dialect, stop);
    if matches!(outcome, Outcome::Parsed | Outcome::Unparsed(_)) {
        remember(key, &outcome);
    }
    outcome
}

// One lint round trip on the text, asking for parse errors alone among its findings. What it lints is thrown away: only whether the text parses is read.
fn judge(text: &str, path: &Path, dialect: &Option<String>, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = program("sqruff") else {
        // No parser to ask is no verdict against the text.
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.arg("lint")
        .arg("-")
        .arg("--stdin-filename")
        .arg(path)
        .args(["--format", "json", "--parsing-errors"]);
    if let Some(dialect) = dialect {
        cmd.arg("--dialect").arg(dialect);
    }
    if let Some(dir) = config(path) {
        cmd.current_dir(&dir);
    }
    let ran = match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) => ran,
        Err(_) => return Outcome::Parsed,
    };
    if ran.stopped {
        return Outcome::Stopped;
    }
    match unparsable(&ran.out) {
        Some(fault) => Outcome::Unparsed(fault),
        None => Outcome::Parsed,
    }
}

// The dialect a text is judged under: an explicit `-- dialect: name` header in the text wins, then a project configuration lets sqruff decide, and only with neither is postgres the fallback.
pub(super) fn dialect(text: &str, path: &Path) -> Option<String> {
    header(text).or_else(|| config(path).is_none().then(|| "postgres".to_string()))
}

// The dialect a text's own header comment names: the first line reading `-- dialect: name`.
fn header(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("--") else {
            continue;
        };
        let Some((key, value)) = rest.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("dialect") {
            let name = value.trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

// The one sqruff configuration standing above this path, or none.
pub(super) fn config(path: &Path) -> Option<PathBuf> {
    let loader = Loader::new();
    path.parent()?
        .ancestors()
        .find(|dir| {
            loader.is_file(&dir.join(".sqruff")) || loader.is_file(&dir.join("sqruff.toml"))
        })
        .map(Path::to_path_buf)
}

// The one `Unparsable section` in sqruff's JSON report, when the text does not parse. Every other finding is a lint, not a parse break.
fn unparsable(out: &str) -> Option<Unparsed> {
    let found = serde_json::from_str::<serde_json::Value>(out.trim()).ok()?;
    for item in found.as_object()?.values() {
        for one in item.as_array().into_iter().flatten() {
            if one.get("message").and_then(|m| m.as_str()) == Some("Unparsable section") {
                let start = one.get("range").and_then(|r| r.get("start"));
                let line = start
                    .and_then(|s| s.get("line"))
                    .and_then(serde_json::Value::as_u64)
                    .map(|n| n as usize);
                let column = start
                    .and_then(|s| s.get("character"))
                    .and_then(serde_json::Value::as_u64)
                    .map(|n| n as usize + 1);
                return Some(Unparsed {
                    line,
                    column,
                    message: "sqruff could not parse this SQL".to_string(),
                });
            }
        }
    }
    None
}

// The verdicts this process has already reached, oldest first.
static MEMO: LazyLock<Mutex<Vec<(u64, Outcome)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn remembered(key: &u64) -> Option<Outcome> {
    lock(&MEMO)
        .iter()
        .find(|(held, _)| held == key)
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
