// The PHP check: runs `php -l` on every written `.php` file, and optionally `phpstan` when available.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::fmt::parse_error_line;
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

// The project root this file belongs to: nearest ancestor holding `composer.json`, else the file's own directory.
pub(super) fn unit(path: &Path) -> Option<PathBuf> {
    if let Some(root) = path
        .ancestors()
        .find(|dir| dir.join("composer.json").is_file())
    {
        return Some(root.to_path_buf());
    }
    if path.is_dir() {
        Some(path.to_path_buf())
    } else {
        path.parent().map(Path::to_path_buf)
    }
}

// The package name from `composer.json`, falling back to the folder name.
pub(super) fn title(root: &Path) -> String {
    let named = std::fs::read_to_string(root.join("composer.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|val| val.get("name").and_then(|n| n.as_str()).map(str::to_string));
    named.unwrap_or_else(|| {
        root.file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default()
    })
}

fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let Some(php) = gate::program("php") else {
        return Check::Unchecked(
            "php was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let files: Vec<&PathBuf> = touched
        .iter()
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("php"))
                && p.is_file()
        })
        .collect();
    if files.is_empty() {
        return Check::Clean;
    }

    let mut faults: Vec<Fault> = Vec::new();
    for file in &files {
        let mut cmd = Command::new(&php);
        cmd.arg("-l").arg(file).current_dir(root);
        let ran = match gate::run(cmd, None, stop) {
            Ok(ran) if ran.stopped => return Check::Unchecked("the turn was stopped".to_string()),
            Ok(ran) => ran,
            Err(_) => return Check::Unchecked("php -l did not run".to_string()),
        };
        if ran.code != Some(0) {
            for stream in [&ran.err, &ran.out] {
                for raw in stream.lines() {
                    if let Some((message, line)) = parse_error_line(raw.trim()) {
                        faults.push(Fault {
                            file: view::rel(root, file),
                            line,
                            message,
                            helps: Vec::new(),
                        });
                        break;
                    }
                }
            }
        }
    }
    if !faults.is_empty() {
        dedup_faults(&mut faults);
        return Check::Faults {
            faults,
            warns: Vec::new(),
        };
    }

    // Optional semantic analysis via `phpstan` when installed.
    let mut warns: Vec<Fault> = Vec::new();
    if let Some(phpstan) = gate::program("phpstan") {
        let mut cmd = Command::new(phpstan);
        cmd.args(["analyse", "--error-format=json", "--no-progress"])
            .args(&files)
            .current_dir(root);
        if let Ok(ran) = gate::run(cmd, None, stop) {
            if ran.stopped {
                return Check::Unchecked("the turn was stopped".to_string());
            }
            warns.extend(parse_phpstan(root, &ran.out));
        }
    }

    dedup_faults(&mut warns);
    if warns.is_empty() {
        Check::Clean
    } else {
        Check::Faults {
            faults: Vec::new(),
            warns,
        }
    }
}

fn parse_phpstan(root: &Path, out: &str) -> Vec<Fault> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(out.trim()) else {
        return Vec::new();
    };
    let Some(files) = val.get("files").and_then(|f| f.as_object()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (file, info) in files {
        let Some(messages) = info.get("messages").and_then(|m| m.as_array()) else {
            continue;
        };
        for item in messages {
            let Some(message) = item.get("message").and_then(|m| m.as_str()) else {
                continue;
            };
            let line = item
                .get("line")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(1) as usize;
            let helps = item
                .get("tip")
                .and_then(|t| t.as_str())
                .map(|t| vec![t.trim().to_string()])
                .unwrap_or_default();
            out.push(Fault {
                file: view::rel(root, Path::new(file)),
                line,
                message: message.trim().to_string(),
                helps,
            });
        }
    }
    out
}

fn dedup_faults(faults: &mut Vec<Fault>) {
    let mut seen: Vec<(String, usize, String)> = Vec::new();
    faults.retain(|f| {
        let key = (f.file.clone(), f.line, f.message.clone());
        if seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
}
