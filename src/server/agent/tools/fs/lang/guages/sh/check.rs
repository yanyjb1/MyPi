// The shell check: shellcheck reads the directory's own scripts and its JSON becomes the diagnostics a report draws.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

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
    let Some(bin) = gate::program("shellcheck") else {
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
            return Check::Unchecked(answer.failure("shellcheck"));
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
        let dialect = outline::dialect(file, &text);
        match out.iter_mut().find(|(held, _)| *held == dialect) {
            Some((_, files)) => files.push(file.clone()),
            None => out.push((dialect, vec![file.clone()])),
        }
    }
    out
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
