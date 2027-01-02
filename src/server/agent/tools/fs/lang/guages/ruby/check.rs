// The Ruby check: runs `ruby -c` on every written Ruby file, and optionally `rubocop` when installed.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::fmt::parse_stderr;
use super::outline::SUFFIXES;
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

fn unit(path: &Path) -> Option<PathBuf> {
    if let Some(root) = path.ancestors().find(|dir| dir.join("Gemfile").is_file()) {
        return Some(root.to_path_buf());
    }
    if path.is_dir() {
        Some(path.to_path_buf())
    } else {
        path.parent().map(Path::to_path_buf)
    }
}

fn title(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let Some(ruby) = gate::program("ruby") else {
        return Check::Unchecked(
            "ruby was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let files: Vec<&PathBuf> = touched
        .iter()
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| SUFFIXES.iter().any(|s| s.eq_ignore_ascii_case(e)))
                && p.is_file()
        })
        .collect();
    if files.is_empty() {
        return Check::Clean;
    }

    let mut faults: Vec<Fault> = Vec::new();
    for file in &files {
        let mut cmd = Command::new(&ruby);
        cmd.arg("-c").arg(file).current_dir(root);
        let ran = match gate::run(cmd, None, stop) {
            Ok(ran) if ran.stopped => return Check::Unchecked("the turn was stopped".to_string()),
            Ok(ran) => ran,
            Err(_) => return Check::Unchecked("ruby -c did not run".to_string()),
        };
        if ran.code != Some(0) {
            let parsed = parse_stderr(&ran.err);
            faults.push(Fault {
                file: view::rel(root, file),
                line: parsed.line.unwrap_or(1),
                message: parsed.message,
                helps: Vec::new(),
            });
        }
    }
    if !faults.is_empty() {
        return Check::Faults {
            faults,
            warns: Vec::new(),
        };
    }

    let mut warns: Vec<Fault> = Vec::new();
    if let Some(rubocop) = gate::program("rubocop") {
        let mut cmd = Command::new(rubocop);
        cmd.args(["--format", "json"]).args(&files).current_dir(root);
        if let Ok(ran) = gate::run(cmd, None, stop) {
            if ran.stopped {
                return Check::Unchecked("the turn was stopped".to_string());
            }
            warns.extend(parse_rubocop(root, &ran.out));
        }
    }

    if warns.is_empty() {
        Check::Clean
    } else {
        Check::Faults {
            faults: Vec::new(),
            warns,
        }
    }
}

fn parse_rubocop(root: &Path, out: &str) -> Vec<Fault> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(out.trim()) else {
        return Vec::new();
    };
    let Some(files) = val.get("files").and_then(|f| f.as_array()) else {
        return Vec::new();
    };
    let mut faults = Vec::new();
    for file_entry in files {
        let Some(path) = file_entry.get("path").and_then(|p| p.as_str()) else {
            continue;
        };
        let Some(offenses) = file_entry.get("offenses").and_then(|o| o.as_array()) else {
            continue;
        };
        for one in offenses {
            let Some(message) = one.get("message").and_then(|m| m.as_str()) else {
                continue;
            };
            let line = one
                .get("location")
                .and_then(|l| l.get("start_line"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(1) as usize;
            let cop = one.get("cop_name").and_then(|c| c.as_str());
            let full = match cop {
                Some(c) => format!("{c}: {message}"),
                None => message.to_string(),
            };
            faults.push(Fault {
                file: view::rel(root, Path::new(path)),
                line,
                message: full,
                helps: Vec::new(),
            });
        }
    }
    faults
}
