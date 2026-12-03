// The YAML parser: serde_yaml judges every document of a text in process, one after another. A text it reads as legal YAML is legal, whatever dialect the document was written for.

use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

// How many verdicts this process remembers.
const CACHE: usize = 32;

// Whether one text parses. A verdict is remembered: the text alone decides it, so nothing of the world around it can go stale.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    let key = hash(text);
    if let Some(hit) = remembered(&key) {
        return hit;
    }
    let outcome = judge(text);
    remember(key, &outcome);
    outcome
}

// One parse, every document of it. libyaml reports the line and the column of the character it refused, both counted from one when a model reads them.
fn judge(text: &str) -> Outcome {
    use serde::Deserialize as _;
    for document in serde_yaml::Deserializer::from_str(text) {
        if let Err(e) = serde_yaml::Value::deserialize(document) {
            let at = e.location();
            return Outcome::Unparsed(Unparsed {
                line: at.as_ref().map(serde_yaml::Location::line),
                column: at.as_ref().map(serde_yaml::Location::column),
                message: e.to_string(),
            });
        }
    }
    Outcome::Parsed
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
