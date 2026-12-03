// The web parser: one biome round trip on a text, and the verdict read off it. It judges a text and never rewrites it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use super::outline::kind;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::Loader;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

// How many verdicts this process remembers.
const CACHE: usize = 32;

// Whether one text parses. A verdict biome reached is remembered; a missing binary is no verdict against the text.
pub(crate) fn format(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    // The verdict belongs to a kind as much as to a text: the same bytes are a page, a stylesheet or a script by the name they are handed over under.
    let key = hash(&format!(
        "{}{}{text}",
        kind(path).unwrap_or(""),
        path.display()
    ));
    if let Some(hit) = remembered(&key) {
        return hit;
    }
    let outcome = judge(text, path, stop);
    if matches!(outcome, Outcome::Parsed | Outcome::Unparsed(_)) {
        remember(key, &outcome);
    }
    outcome
}

// One biome round trip on the text: the answer it gave, or `None` when the binary never answered. `switch` starts the formatter of this kind; a commit asks for none, and takes the repository's own answer instead.
pub(super) fn round(
    text: &str,
    path: &Path,
    switch: Option<&str>,
    stop: &Arc<Stop>,
) -> Option<gate::Ran> {
    let mut cmd = Command::new(gate::beside("biome"));
    cmd.arg("format")
        .arg(format!("--stdin-file-path={}", path.display()));
    if let Some(switch) = switch {
        cmd.arg(switch);
    }
    if let Some(config) = config(path, &Loader::new()) {
        cmd.current_dir(&config);
        cmd.arg(format!("--config-path={}", config.display()));
    }
    gate::run(cmd, Some(text.as_bytes()), stop).ok()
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

// The switch that turns biome's formatter on for this kind. A repository may leave its formatters off, and a formatter that is off answers nothing about the text: it hands the text back as it came, whatever the text holds.
fn flag(path: &Path) -> &'static str {
    match kind(path) {
        Some("css") => "--css-formatter-enabled=true",
        Some("js") => "--javascript-formatter-enabled=true",
        _ => "--html-formatter-enabled=true",
    }
}

// One parser round trip. What it lays out is thrown away: only its verdict is read.
fn judge(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let Some(ran) = round(text, path, Some(flag(path)), stop) else {
        return Outcome::Parsed;
    };
    if ran.stopped {
        return Outcome::Stopped;
    }
    if ran.err.contains("is ignored") {
        return Outcome::Unparsed(Unparsed {
            line: None,
            column: None,
            message:
                "biome skipped this path: the configuration of its directory does not include it"
                    .to_string(),
        });
    }
    if ran.code == Some(0) {
        return Outcome::Parsed;
    }
    Outcome::Unparsed(parse(&ran.err))
}

// biome's stderr, cut to the position a model can act on.
fn parse(stderr: &str) -> Unparsed {
    let mut message: Option<String> = None;
    let mut place = None;
    for raw in stderr.lines() {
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
        let said = trimmed.strip_prefix('×').map(str::trim).or_else(|| {
            trimmed
                .strip_prefix("× ")
                .map(str::trim)
                .filter(|said| !said.starts_with('['))
        });
        if let Some(said) = said
            && !said.starts_with("The content was not formatted")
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

// The line and the column inside a `stdin:1:7` position, when the sentence carries them.
fn spot(said: &str) -> Option<(usize, Option<usize>)> {
    let bytes = said.as_bytes();
    for at in 0..bytes.len() {
        if bytes[at] != b':' {
            continue;
        }
        let digits = digit_run(bytes, at + 1);
        let after = at + 1 + digits.len();
        if digits.is_empty() || bytes.get(after) != Some(&b':') {
            continue;
        }
        let Ok(line) = digits.parse::<usize>() else {
            continue;
        };
        let column = digit_run(bytes, after + 1);
        return Some((line, column.parse().ok()));
    }
    None
}

// The run of ASCII digits starting at `at`, read straight off the bytes.
fn digit_run(bytes: &[u8], at: usize) -> &str {
    let end = bytes[at..]
        .iter()
        .position(|b| !b.is_ascii_digit())
        .map_or(bytes.len(), |n| at + n);
    std::str::from_utf8(&bytes[at..end]).unwrap_or("")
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
