// The Zig check: `zig ast-check --color off` inspects every written `.zig` file for syntax and ZIR-level semantic errors.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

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

// The project root this file belongs to: nearest ancestor holding `build.zig`, or the file's own directory for standalone `.zig` files.
pub(super) fn unit(path: &Path) -> Option<PathBuf> {
    if let Some(root) = path.ancestors().find(|dir| dir.join("build.zig").is_file()) {
        return Some(root.to_path_buf());
    }
    if path.is_dir() {
        Some(path.to_path_buf())
    } else {
        path.parent().map(Path::to_path_buf)
    }
}

// The project name from `build.zig.zon`, falling back to the folder name.
pub(super) fn title(root: &Path) -> String {
    let named = std::fs::read_to_string(root.join("build.zig.zon"))
        .ok()
        .and_then(|text| zon_name(&text));
    named.unwrap_or_else(|| {
        root.file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default()
    })
}

fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let Some(bin) = gate::program("zig") else {
        return Check::Unchecked(
            "zig was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let files: Vec<&PathBuf> = touched
        .iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("zig") && p.is_file())
        .collect();
    if files.is_empty() {
        return Check::Clean;
    }

    let mut faults: Vec<Fault> = Vec::new();
    for file in files {
        let mut cmd = Command::new(&bin);
        cmd.args(["ast-check", "--color", "off"])
            .arg(file)
            .current_dir(root);
        let ran = match gate::run(cmd, None, stop) {
            Ok(ran) if ran.stopped => return Check::Unchecked("the turn was stopped".to_string()),
            Ok(ran) => ran,
            Err(_) => return Check::Unchecked("zig ast-check did not run".to_string()),
        };
        if ran.code != Some(0) {
            faults.extend(parse_diagnostics(root, root, &ran.err));
        }
    }

    dedup_faults(&mut faults);
    if faults.is_empty() {
        Check::Clean
    } else {
        Check::Faults {
            faults,
            warns: Vec::new(),
        }
    }
}

// Parse `path:line:col: error: msg` and attach trailing `note:` lines as helps on the previous fault.
pub(super) fn parse_diagnostics(root: &Path, dir: &Path, stderr: &str) -> Vec<Fault> {
    let mut out: Vec<Fault> = Vec::new();
    for raw in stderr.lines() {
        let trimmed = raw.trim();
        let Some((file, line, rest)) = split_location(trimmed) else {
            continue;
        };
        if let Some(msg) = rest.strip_prefix("error:") {
            out.push(Fault {
                file: named(root, dir, &file),
                line,
                message: msg.trim().to_string(),
                helps: Vec::new(),
            });
        } else if let Some(note) = rest.strip_prefix("note:")
            && let Some(last) = out.last_mut()
        {
            last.helps.push(note.trim().to_string());
        }
    }
    out
}

// Split `path:line:col: tail` into `(path, line, tail)`, tolerating a Windows drive prefix.
pub(super) fn split_location(text: &str) -> Option<(String, usize, &str)> {
    let bytes = text.as_bytes();
    let offset = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        2
    } else {
        0
    };
    let rest = &text[offset..];
    let first_colon = rest.find(':')?;
    let file = text[..offset + first_colon].trim();
    if file.is_empty() || !file.ends_with(".zig") {
        return None;
    }
    let after_file = &rest[first_colon + 1..];
    let second_colon = after_file.find(':')?;
    let line = after_file[..second_colon].trim().parse::<usize>().ok()?;
    let after_line = &after_file[second_colon + 1..];
    let tail = match after_line.find(':') {
        Some(third) if after_line[..third].trim().parse::<usize>().is_ok() => {
            after_line[third + 1..].trim()
        }
        _ => after_line.trim(),
    };
    Some((file.to_string(), line, tail))
}

pub(super) fn named(root: &Path, dir: &Path, file: &str) -> String {
    let path = Path::new(file);
    if path.is_absolute() {
        view::rel(root, path)
    } else {
        view::rel(root, &dir.join(path))
    }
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

fn zon_name(text: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.split("//").next().unwrap_or(line).trim();
        let Some(rest) = trimmed.strip_prefix(".name") else {
            continue;
        };
        let rest = rest.trim_start().strip_prefix('=')?.trim();
        let val = rest.trim_end_matches(',').trim();
        let cleaned = val
            .strip_prefix('.')
            .or_else(|| val.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
            .unwrap_or(val)
            .trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }
    None
}
