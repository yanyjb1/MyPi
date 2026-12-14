// The SQL check: sqruff lints the files a batch wrote, and its findings become the faults a report draws.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use super::parse;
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

// The unit a script belongs to: the directory it sits in, since SQL names no source directory.
fn unit(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_path_buf)
}

// What a report calls that unit.
fn title(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// Lint the scripts this batch wrote, one sqruff pass per file for each file's own dialect header; a batch checks once, and only the turn's stop ends it. Every finding is a warning, since a linter's own findings must never halt a batch that only needs to hear them.
fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let files: Vec<&PathBuf> = touched
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("sql"))
        .collect();
    if files.is_empty() {
        return Check::Clean;
    }
    let Some(bin) = program("sqruff") else {
        return Check::Unchecked(
            "sqruff was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let mut warns: Vec<Fault> = Vec::new();
    for file in files {
        let mut cmd = Command::new(&bin);
        cmd.arg("lint")
            .arg(file)
            .args(["--format", "json", "--parsing-errors"]);
        let text = std::fs::read_to_string(file).unwrap_or_default();
        if let Some(dialect) = parse::dialect(&text, file) {
            cmd.arg("--dialect").arg(dialect);
        }
        let ran = match gate::run(cmd, None, stop) {
            Ok(ran) => ran,
            Err(_) => return Check::Unchecked("sqruff did not run".to_string()),
        };
        if ran.stopped {
            return Check::Unchecked("the turn was stopped".to_string());
        }
        match report(root, file, &ran) {
            Ok(found) => warns.extend(found),
            Err(why) => return Check::Unchecked(why),
        }
    }
    warns.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    if warns.is_empty() {
        Check::Clean
    } else {
        Check::Faults {
            faults: Vec::new(),
            warns,
        }
    }
}

// One file's sqruff report: its findings as faults, an empty list when it is clean, and the reason when sqruff left nothing a reader could use.
fn report(root: &Path, file: &Path, ran: &gate::Ran) -> Result<Vec<Fault>, String> {
    let Ok(found) = serde_json::from_str::<serde_json::Value>(ran.out.trim()) else {
        // A lint that found nothing prints an empty report; one that refused says why on its stderr.
        return if ran.code == Some(0) {
            Ok(Vec::new())
        } else {
            Err(failure(ran))
        };
    };
    let mut out = Vec::new();
    for item in found
        .as_object()
        .into_iter()
        .flat_map(|object| object.values())
    {
        for one in item.as_array().into_iter().flatten() {
            if let Some(fault) = fault(root, file, one) {
                out.push(fault);
            }
        }
    }
    Ok(out)
}

// Why sqruff ran and left nothing a reader could use.
fn failure(ran: &gate::Ran) -> String {
    let said = ran
        .err
        .lines()
        .chain(ran.out.lines())
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string());
    let code = match ran.code {
        Some(code) => code.to_string(),
        None => "a signal".to_string(),
    };
    match said {
        Some(line) => format!("sqruff exited with {code}: {line}"),
        None => format!("sqruff exited with {code} without a word"),
    }
}

// One sqruff finding as a fault: its line, what it said and the rule it named.
fn fault(root: &Path, file: &Path, one: &serde_json::Value) -> Option<Fault> {
    let message = one
        .get("message")
        .and_then(|m| m.as_str())?
        .trim()
        .to_string();
    let line = one
        .get("range")
        .and_then(|range| range.get("start"))
        .and_then(|start| start.get("line"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(1) as usize;
    let message = match one.get("code").and_then(|code| code.as_str()) {
        Some(code) => format!("{code} {message}"),
        None => message,
    };
    Some(Fault {
        file: view::rel(root, file),
        line,
        message,
        helps: Vec::new(),
    })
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
