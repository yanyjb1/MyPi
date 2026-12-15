// SQL syntax gate (`sqruff lint --parsing-errors`) and commit-time formatter (`sqruff fix`).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::Loader;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo<(Option<String>, u64)> = ParseMemo::new();

// Dry-run syntax gate: checks whether one SQL text parses under its dialect without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let dialect = dialect(text, path);
    MEMO.get_or((dialect.clone(), hash_text(text)), || {
        judge(text, path, &dialect, stop)
    })
}

// Commit-time formatter: sets a SQL text with `sqruff fix`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("sqruff")?);
    cmd.arg("fix")
        .arg("-")
        .arg("--stdin-filename")
        .arg(path)
        .args(["-f", "none"]);
    if let Some(dialect) = dialect(text, path) {
        cmd.arg("--dialect").arg(dialect);
    }
    if let Some(dir) = config(path) {
        cmd.current_dir(&dir);
    }
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, path: &Path, dialect: &Option<String>, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("sqruff") else {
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

// The dialect a text is judged under: `-- dialect: name` header wins, then project config, else `postgres`.
pub(super) fn dialect(text: &str, path: &Path) -> Option<String> {
    header(text).or_else(|| config(path).is_none().then(|| "postgres".to_string()))
}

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

fn config(path: &Path) -> Option<PathBuf> {
    let loader = Loader::new();
    path.parent()?
        .ancestors()
        .find(|dir| {
            loader.is_file(&dir.join(".sqruff")) || loader.is_file(&dir.join("sqruff.toml"))
        })
        .map(Path::to_path_buf)
}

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
