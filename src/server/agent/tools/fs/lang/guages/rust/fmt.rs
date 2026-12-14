// Rust syntax gate and commit-time formatter, sharing one `rustfmt` invocation and edition lookup.

use std::collections::HashMap;
use std::hash::{Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

const CACHE: usize = 32;
const DEFAULT_EDITION: &str = "2021";

// Dry-run syntax gate: judges whether `text` parses without rewriting it. Verdicts are cached by `(edition, hash)`.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let edition = edition(path);
    let key = (edition.clone(), hash(text));
    if let Some(hit) = remembered(&key) {
        return hit;
    }
    let outcome = match run_rustfmt(text, &edition, stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => Outcome::Unparsed(parse_stderr(&ran.err)),
        Err(_) => Outcome::Parsed,
    };
    if matches!(outcome, Outcome::Parsed | Outcome::Unparsed(_)) {
        remember(key, &outcome);
    }
    outcome
}

// Commit-time formatter: returns formatted text when `rustfmt` succeeds, `None` otherwise.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let edition = edition(path);
    let ran = run_rustfmt(text, &edition, stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn run_rustfmt(text: &str, edition: &str, stop: &Arc<Stop>) -> std::io::Result<gate::Ran> {
    let mut cmd = Command::new(gate::beside("rustfmt"));
    cmd.args(["--edition", edition, "--emit", "stdout", "--quiet"]);
    gate::run(cmd, Some(text.as_bytes()), stop)
}

// Crate edition from the nearest `Cargo.toml` above `path`, cached per directory.
fn edition(path: &Path) -> String {
    static EDITIONS: LazyLock<Mutex<HashMap<PathBuf, String>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let Some(dir) = path.parent() else {
        return DEFAULT_EDITION.to_string();
    };
    if let Some(held) = lock(&EDITIONS).get(dir) {
        return held.clone();
    }
    let found = edition_at(dir);
    lock(&EDITIONS).insert(dir.to_path_buf(), found.clone());
    found
}

fn edition_at(dir: &Path) -> String {
    for at in dir.ancestors() {
        let manifest = at.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        if let Some(edition) = std::fs::read_to_string(&manifest)
            .ok()
            .and_then(|text| edition_of(&text))
        {
            return edition;
        }
    }
    DEFAULT_EDITION.to_string()
}

fn edition_of(manifest: &str) -> Option<String> {
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some(rest) = line.strip_prefix("edition") else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('.') {
            if after.trim_start().starts_with("workspace") {
                return None;
            }
            continue;
        }
        let Some(value) = rest.strip_prefix('=') else {
            continue;
        };
        let value = value.trim().trim_matches(['"', '\'']);
        if matches!(value, "2015" | "2018" | "2021" | "2024") {
            return Some(value.to_string());
        }
    }
    None
}

fn parse_stderr(stderr: &str) -> Unparsed {
    let mut message: Option<String> = None;
    let mut place = None;
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        if let Some(rest) = trimmed.strip_prefix("--> ") {
            place = position(rest);
            continue;
        }
        if message.is_some() {
            continue;
        }
        let cleaned = trimmed.strip_prefix("error: ").or_else(|| {
            trimmed
                .strip_prefix("error[")
                .and_then(|rest| rest.split_once("]: ").map(|(_, tail)| tail))
        });
        if let Some(cleaned) = cleaned {
            message = Some(cleaned.trim_end_matches(':').to_string());
        }
    }
    Unparsed {
        line: place.map(|(line, _)| line),
        column: place.and_then(|(_, column)| column),
        message: message.unwrap_or_else(|| "rustfmt refused the text".to_string()),
    }
}

fn position(rest: &str) -> Option<(usize, Option<usize>)> {
    let mut parts = rest.split(':');
    parts.next()?;
    let line = parts.next()?.trim().parse().ok()?;
    let column = parts.next().and_then(|col| col.trim().parse().ok());
    Some((line, column))
}

type Key = (String, u64);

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

fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn hash(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}
