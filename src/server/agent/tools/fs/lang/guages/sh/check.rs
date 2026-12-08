// The shell check: shellcheck reads the directory's own scripts and its JSON becomes the diagnostics a report draws.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::Checker;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::verdict::{Check, Fault};

use super::outline::{self, Dialect};

// What this language owes the tools as a checker.
pub(crate) const CHECKER: Checker = Checker {
    unit,
    title,
    shown: view::rel,
    run,
};

// The unit this file belongs to: the shell names no source directory, so the folder holding the file is the one unit.
pub(super) fn unit(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_path_buf)
}

// The folder's own name, which is all a script directory is known by.
pub(super) fn title(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

// One directory's turn: shellcheck over every script this batch wrote into it, one pass per dialect the texts ask for. A batch checks once, and only the turn's stop ends it.
fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let Some(bin) = program("shellcheck") else {
        return Check::Unchecked(
            "shellcheck was found neither beside this executable nor on PATH".to_string(),
        );
    };
    if touched.is_empty() {
        return Check::Clean;
    }
    let loader = Loader::new();
    let mut faults: Vec<Fault> = Vec::new();
    let mut warns: Vec<Fault> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for (dialect, files) in groups(touched, &loader) {
        let Some(name) = dialect.shellcheck() else {
            notes.push(format!("shellcheck reads no {}", dialect.interpreter()));
            continue;
        };
        let mut cmd = Command::new(&bin);
        cmd.args(["-f", "json1", "-s", name, "--"]);
        for file in &files {
            cmd.arg(file);
        }
        let Ok(answer) = gate::run(cmd, None, stop) else {
            return Check::Unchecked("shellcheck could not be run".to_string());
        };
        if answer.stopped {
            return Check::Unchecked("the turn was stopped".to_string());
        }
        // An answer shellcheck could not put into its own report is one it never reached.
        if answer.code != Some(0) && answer.out.trim().is_empty() {
            return Check::Unchecked(failure(&answer));
        }
        let (found, said) = reported(root, &answer.out);
        faults.extend(found);
        warns.extend(said);
    }
    faults.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    warns.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    if !faults.is_empty() || !warns.is_empty() {
        return Check::Faults { faults, warns };
    }
    if !notes.is_empty() {
        return Check::Unchecked(notes.join("; "));
    }
    Check::Clean
}

// The batch's scripts cut by the dialect each one asks for: shellcheck reads one dialect a turn, and one folder mixes them.
fn groups(touched: &[PathBuf], loader: &Loader) -> Vec<(Dialect, Vec<PathBuf>)> {
    let mut out: Vec<(Dialect, Vec<PathBuf>)> = Vec::new();
    for file in touched {
        // A script this batch wrote is read whole, and its dialect stands on the first line.
        let text = loader.read(file).unwrap_or_default();
        let dialect = outline::dialect(&text);
        match out.iter_mut().find(|(held, _)| *held == dialect) {
            Some((_, files)) => files.push(file.clone()),
            None => out.push((dialect, vec![file.clone()])),
        }
    }
    out
}

// What a shellcheck that reported nothing said about itself.
fn failure(ran: &gate::Ran) -> String {
    let said = ran
        .err
        .lines()
        .chain(ran.out.lines())
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string());
    match said {
        Some(line) => format!("shellcheck exited with {}: {line}", code(ran)),
        None => format!("shellcheck exited with {}", code(ran)),
    }
}

fn code(ran: &gate::Ran) -> String {
    ran.code
        .map_or_else(|| "a signal".to_string(), |code| code.to_string())
}

// The errors and the warnings of one report: every finding, at the position it names.
fn reported(root: &Path, out: &str) -> (Vec<Fault>, Vec<Fault>) {
    let mut faults: Vec<Fault> = Vec::new();
    let mut warns: Vec<Fault> = Vec::new();
    let Ok(report) = serde_json::from_str::<serde_json::Value>(out.trim()) else {
        return (faults, warns);
    };
    let Some(found) = report.as_array() else {
        return (faults, warns);
    };
    for one in found {
        let Some(file) = one.get("file").and_then(|f| f.as_str()) else {
            continue;
        };
        let Some(message) = one.get("message").and_then(|m| m.as_str()) else {
            continue;
        };
        let line = one
            .get("line")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1) as usize;
        let level = one
            .get("level")
            .and_then(|l| l.as_str())
            .unwrap_or("warning");
        let list = if level == "error" {
            &mut faults
        } else {
            &mut warns
        };
        list.push(Fault {
            file: view::rel(root, Path::new(file)),
            line,
            message: message.trim().to_string(),
            helps: helps(one),
        });
    }
    (faults, warns)
}

// What shellcheck says would fix one finding: the text it would put in place, when it says.
fn helps(one: &serde_json::Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for replacement in one
        .get("fix")
        .and_then(|fix| fix.get("replacements"))
        .and_then(|rows| rows.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        let Some(text) = replacement
            .get("replacement")
            .and_then(|text| text.as_str())
        else {
            continue;
        };
        let said = text.trim();
        if !said.is_empty() && !said.contains('\n') && !out.iter().any(|held| held == said) {
            out.push(said.to_string());
        }
    }
    out.truncate(2);
    out
}

// A program of the toolchain: beside this executable first, then whatever PATH holds.
pub(super) fn program(name: &str) -> Option<PathBuf> {
    static FOUND: LazyLock<Mutex<std::collections::HashMap<String, Option<PathBuf>>>> =
        LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));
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
    let named = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let dirs = std::env::var_os("PATH")?;
    std::env::split_paths(&dirs)
        .map(|dir| dir.join(&named))
        .find(|candidate| candidate.is_file())
}

// A lock that survives a panicking holder: the state behind it is a cache, never a promise.
fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
