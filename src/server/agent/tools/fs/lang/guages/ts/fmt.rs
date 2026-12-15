// TypeScript syntax gate and commit-time formatter via `biome`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::verdict::{
    Fault, Outcome, ParseMemo, Unparsed, hash_text,
};

static MEMO: ParseMemo<(PathBuf, u64)> = ParseMemo::new();

// Dry-run syntax gate: checks whether one TypeScript text parses under biome without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or((path.to_path_buf(), hash_text(text)), || {
        ask(text, path, stop)
    })
}

// Commit-time formatter: sets a TypeScript text with `biome format`, or `None` when unavailable, excluded, or refused.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("biome")?);
    cmd.arg("format")
        .arg("--javascript-formatter-enabled=true")
        .arg(format!("--stdin-file-path={}", path.display()));
    if let Some(config) = config(path, &Loader::new()) {
        cmd.current_dir(&config);
        cmd.arg(format!("--config-path={}", config.display()));
    }
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    if ran.code != Some(0) || ignored(&ran.err) {
        return None;
    }
    Some(ran.out)
}

fn ask(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("biome") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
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
        return Outcome::Skipped(
            "biome skipped this path: the project's configuration does not include it".to_string(),
        );
    }
    if ran.code == Some(0) {
        return Outcome::Parsed;
    }
    Outcome::Unparsed(refusal(&ran.err, &ran.out))
}

// The nearest directory above `path` holding `biome.json` or `biome.jsonc`.
pub(super) fn config(path: &Path, loader: &Loader) -> Option<PathBuf> {
    path.parent()?
        .ancestors()
        .find(|dir| {
            loader.is_file(&dir.join("biome.json")) || loader.is_file(&dir.join("biome.jsonc"))
        })
        .map(Path::to_path_buf)
}

pub(super) fn ignored(err: &str) -> bool {
    err.contains("is ignored")
}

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
