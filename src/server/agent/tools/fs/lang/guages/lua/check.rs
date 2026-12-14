// The Lua check: selene lints the files a batch wrote, and its findings become the faults a report draws.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::Checker;
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::verdict::{Check, Fault};

// What this language owes the tools as a checker.
pub(crate) const CHECKER: Checker = Checker {
    unit,
    title,
    shown: view::rel,
    run,
};

// The unit a script belongs to: the directory it sits in, since Lua names no source directory.
fn unit(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_path_buf)
}

// What a report calls that unit.
fn title(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// Lint the scripts this batch wrote in one selene pass; a batch checks once, and only the turn's stop ends it. A finding selene calls an error reaches the report as one, every other finding as a warning, since a linter's own findings must never halt a batch that only needs to hear them.
fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let files: Vec<&PathBuf> = touched
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("lua"))
        .collect();
    if files.is_empty() {
        return Check::Clean;
    }
    let Some(bin) = program("selene") else {
        return Check::Unchecked(
            "selene was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let mut cmd = Command::new(bin);
    cmd.args(["--display-style", "Json2", "--no-summary"])
        .args(&files)
        .current_dir(root);
    let ran = match gate::run(cmd, None, stop) {
        Ok(ran) => ran,
        Err(_) => return Check::Unchecked("selene did not run".to_string()),
    };
    if ran.stopped {
        return Check::Unchecked("the turn was stopped".to_string());
    }
    let mut faults: Vec<Fault> = Vec::new();
    let mut warns: Vec<Fault> = Vec::new();
    for line in ran.out.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(found) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if found.get("type").and_then(|t| t.as_str()) != Some("Diagnostic") {
            continue;
        }
        let Some(fault) = fault(root, &found) else {
            continue;
        };
        if found.get("severity").and_then(|s| s.as_str()) == Some("Error") {
            faults.push(fault);
        } else {
            warns.push(fault);
        }
    }
    faults.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    warns.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    if faults.is_empty() && warns.is_empty() {
        Check::Clean
    } else {
        Check::Faults { faults, warns }
    }
}

// One selene diagnostic as a fault: its file, the line its primary label points at, its code and what it said.
fn fault(root: &Path, found: &serde_json::Value) -> Option<Fault> {
    let label = found.get("primary_label")?;
    let file = label.get("filename").and_then(|f| f.as_str())?;
    let said = found
        .get("message")
        .and_then(|m| m.as_str())?
        .trim()
        .to_string();
    let message = match found.get("code").and_then(|c| c.as_str()) {
        Some(code) => format!("{code} {said}"),
        None => said,
    };
    let line = label
        .get("span")
        .and_then(|span| span.get("start_line"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as usize
        + 1;
    let path = file_path(root, file);
    Some(Fault {
        file: view::rel(root, &path),
        line,
        message,
        helps: Vec::new(),
    })
}

// A selene filename as a path: absolute as it stands, otherwise against the unit's root.
fn file_path(root: &Path, file: &str) -> PathBuf {
    let named = Path::new(file);
    if named.is_absolute() {
        named.to_path_buf()
    } else {
        root.join(named)
    }
}

// A program of the toolchain: beside this executable first, then whatever PATH holds; `None` when neither has one.
pub(super) fn program(name: &str) -> Option<PathBuf> {
    static FOUND: LazyLock<Mutex<HashMap<String, Option<PathBuf>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Some(hit) = lock(&FOUND).get(name) {
        return hit.clone();
    }
    let beside = gate::beside(name);
    let found = beside.is_file().then_some(beside).or_else(|| on_path(name));
    lock(&FOUND).insert(name.to_string(), found.clone());
    found
}

// The one a shell would find first, walking the search path's own directories.
fn on_path(name: &str) -> Option<PathBuf> {
    let dirs = std::env::var_os("PATH")?;
    std::env::split_paths(&dirs)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

// A lock that survives a panicking holder: the state behind it is a cache, never a promise.
fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
