// The TypeScript syntax gate: one biome round trip on a text, and the verdict read off it. It judges a text and never rewrites it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::verdict::{Fault, Outcome, Unparsed};

// How many verdicts this process remembers.
const CACHE: usize = 32;

// Where biome stands: beside this executable first, then whatever PATH holds.
pub(super) fn biome() -> PathBuf {
    let near = gate::beside("biome");
    if near.is_file() {
        return near;
    }
    let named = if cfg!(windows) { "biome.exe" } else { "biome" };
    std::env::var_os("PATH")
        .and_then(|dirs| {
            std::env::split_paths(&dirs)
                .map(|dir| dir.join(named))
                .find(|candidate| candidate.is_file())
        })
        .unwrap_or(near)
}

// Whether one text parses. A verdict biome reached is remembered; a missing binary says nothing about the text and must not outlive the moment.
pub(crate) fn judge(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let key = hash(text, path);
    if let Some(hit) = remembered(key) {
        return hit;
    }
    let outcome = ask(text, path, stop);
    if matches!(outcome, Outcome::Parsed | Outcome::Unparsed(_)) {
        remember(key, &outcome);
    }
    outcome
}

// One biome round trip: the text goes down stdin under the path it will be written to, so biome reads the right grammar. The judge reads the one configuration standing above the file: biome otherwise walks past it to a second one higher up and refuses to read either. A project that excluded this path, or turned its formatter off, would echo the text back untouched at a clean exit, so that answer is read as a refusal of the path rather than a pass.
fn ask(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let mut cmd = Command::new(biome());
    cmd.arg("format")
        .arg("--javascript-formatter-enabled=true")
        .arg(format!("--stdin-file-path={}", path.display()));
    if let Some(config) = config(path, &Loader::new()) {
        cmd.current_dir(&config);
        cmd.arg(format!("--config-path={}", config.display()));
    }
    let Ok(ran) = gate::run(cmd, Some(text.as_bytes()), stop) else {
        return Outcome::Parsed;
    };
    if ran.stopped {
        return Outcome::Stopped;
    }
    if ignored(&ran.err) {
        return Outcome::Unparsed(Unparsed {
            line: None,
            column: None,
            message: "biome skipped this path: the project's configuration does not include it"
                .to_string(),
        });
    }
    if ran.code == Some(0) {
        return Outcome::Parsed;
    }
    Outcome::Unparsed(refusal(&ran.err, &ran.out))
}

// The one biome configuration standing above this path: the nearest directory holding one. The search stops there, since biome refuses a second configuration above the first it read.
pub(super) fn config(path: &Path, loader: &Loader) -> Option<PathBuf> {
    path.parent()?
        .ancestors()
        .find(|dir| {
            loader.is_file(&dir.join("biome.json")) || loader.is_file(&dir.join("biome.jsonc"))
        })
        .map(Path::to_path_buf)
}

// Whether biome skipped the text instead of reading it: an excluded path is echoed back untouched, at exit code 0.
pub(super) fn ignored(err: &str) -> bool {
    err.contains("is ignored")
}

// biome's refusal, cut to the position a model can act on.
fn refusal(err: &str, out: &str) -> Unparsed {
    let mut message: Option<String> = None;
    let mut place = None;
    for raw in err.lines().chain(out.lines()) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if place.is_none() {
            place = spot(trimmed);
        }
        if message.is_some() {
            continue;
        }
        if let Some(said) = trimmed.strip_prefix('×').map(str::trim)
            && !said.starts_with("Code formatting aborted")
        {
            message = Some(said.trim_end_matches(':').trim().to_string());
        }
    }
    Unparsed {
        line: place.map(|(line, _)| line),
        column: place.and_then(|(_, column)| column),
        message: message.unwrap_or_else(|| "biome refused the text".to_string()),
    }
}

// The last line and column inside a `…:2:1` position, when the sentence carries them.
fn spot(said: &str) -> Option<(usize, Option<usize>)> {
    let chars: Vec<char> = said.chars().collect();
    let mut found = None;
    for at in 0..chars.len() {
        if chars[at] != ':' {
            continue;
        }
        let digits: String = chars[at + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let after = at + 1 + digits.len();
        if digits.is_empty() || chars.get(after) != Some(&':') {
            continue;
        }
        let Ok(line) = digits.parse::<usize>() else {
            continue;
        };
        let column: String = chars[after + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        found = Some((line, column.parse().ok()));
    }
    found
}

pub(super) fn biome_fault(root: &Path, base: &Path, one: &serde_json::Value) -> Option<Fault> {
    let message = one
        .get("message")
        .and_then(|m| m.as_str())?
        .trim()
        .to_string();
    let place = one.get("location")?;
    let file = place.get("path").and_then(|p| p.as_str())?;
    let line = place
        .get("start")
        .and_then(|s| s.get("line"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(1) as usize;
    let mut helps: Vec<String> = Vec::new();
    if let Some(category) = one.get("category").and_then(|c| c.as_str()) {
        helps.push(category.to_string());
    }
    Some(Fault {
        file: view::rel(root, &base.join(file)),
        line,
        message,
        helps,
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

// A text's content hash, under the path it is read as: a project's own configuration decides what one text reads as, so the path is part of the answer.
fn hash(text: &str, path: &Path) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    path.hash(&mut hasher);
    hasher.finish()
}
