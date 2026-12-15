// Web syntax gate and commit-time formatter via `biome` (HTML, CSS, JS).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::outline::kind;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::Loader;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo<(Option<&'static str>, PathBuf, u64)> = ParseMemo::new();

// Dry-run syntax gate: checks whether one HTML/CSS/JS text parses under biome without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or((kind(path), path.to_path_buf(), hash_text(text)), || {
        judge(text, path, stop)
    })
}

// Commit-time formatter: sets a web file with `biome format`, or `None` when unavailable, excluded, or refused.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let ran = round(text, path, None, stop)?;
    if ran.stopped || ran.code != Some(0) || ran.err.contains("is ignored") {
        return None;
    }
    Some(ran.out)
}

fn round(text: &str, path: &Path, switch: Option<&str>, stop: &Arc<Stop>) -> Option<gate::Ran> {
    let mut cmd = Command::new(gate::program("biome")?);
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

// The nearest directory above `path` holding `biome.json` or `biome.jsonc`.
pub(super) fn config(path: &Path, loader: &Loader) -> Option<PathBuf> {
    path.parent()?
        .ancestors()
        .find(|dir| {
            loader.is_file(&dir.join("biome.json")) || loader.is_file(&dir.join("biome.jsonc"))
        })
        .map(Path::to_path_buf)
}

fn flag(path: &Path) -> &'static str {
    match kind(path) {
        Some("css") => "--css-formatter-enabled=true",
        Some("js") => "--javascript-formatter-enabled=true",
        _ => "--html-formatter-enabled=true",
    }
}

fn judge(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let Some(ran) = round(text, path, Some(flag(path)), stop) else {
        return Outcome::Parsed;
    };
    if ran.stopped {
        return Outcome::Stopped;
    }
    if ran.err.contains("is ignored") {
        return Outcome::Skipped(
            "biome skipped this path: the configuration of its directory does not include it"
                .to_string(),
        );
    }
    if ran.code == Some(0) {
        return Outcome::Parsed;
    }
    Outcome::Unparsed(parse_stderr(&ran.err))
}

fn parse_stderr(stderr: &str) -> Unparsed {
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

fn digit_run(bytes: &[u8], at: usize) -> &str {
    let end = bytes[at..]
        .iter()
        .position(|b| !b.is_ascii_digit())
        .map_or(bytes.len(), |n| at + n);
    std::str::from_utf8(&bytes[at..end]).unwrap_or("")
}
