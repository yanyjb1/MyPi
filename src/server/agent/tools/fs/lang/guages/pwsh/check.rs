// The PowerShell check: PSScriptAnalyzer reads the folder's own scripts and its JSON report becomes the diagnostics a report draws.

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

// The script PSScriptAnalyzer runs under: the batch's files arrive as one JSON array on stdin, each is analyzed alone, the severity reads as its own word, and the report leaves as one compressed JSON array.
const ANALYZE: &str = "Import-Module PSScriptAnalyzer -ErrorAction Stop\n\
$files = @([Console]::In.ReadToEnd() | ConvertFrom-Json)\n\
$o = @()\n\
foreach ($f in $files) { $o += @(Invoke-ScriptAnalyzer -Path $f -ErrorAction Stop) }\n\
$o = @($o | Select-Object @{n='Severity';e={[string]$_.Severity}}, ScriptName, Line, Message)\n\
ConvertTo-Json -InputObject $o -Depth 4 -Compress";

// The unit this file belongs to: the folder holding the file is the one unit.
pub(super) fn unit(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_path_buf)
}

// The folder's own name, which is all a script directory is known by.
pub(super) fn title(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

// One directory's turn: PSScriptAnalyzer over every script this batch wrote into it. A batch checks once, and only the turn's stop ends it.
fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let Some(bin) = program("pwsh") else {
        return Check::Unchecked(
            "pwsh was found neither beside this executable nor on PATH".to_string(),
        );
    };
    if touched.is_empty() {
        return Check::Clean;
    }
    let mut cmd = Command::new(&bin);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ANALYZE]);
    // The batch's files go down stdin as one JSON array, since a trailing argument never reaches `$args` under `-Command`.
    let paths = serde_json::Value::Array(
        touched
            .iter()
            .map(|file| serde_json::Value::String(file.display().to_string()))
            .collect(),
    );
    let Ok(answer) = gate::run(cmd, Some(paths.to_string().as_bytes()), stop) else {
        return Check::Unchecked("pwsh could not be run".to_string());
    };
    if answer.stopped {
        return Check::Unchecked("the turn was stopped".to_string());
    }
    // An answer pwsh could not put into its own report is one it never reached; the missing module is the common case.
    if answer.code != Some(0) && answer.out.trim().is_empty() {
        return Check::Unchecked(failure(&answer));
    }
    let (faults, warns) = reported(root, &answer.out);
    if faults.is_empty() && warns.is_empty() {
        return Check::Clean;
    }
    Check::Faults { faults, warns }
}

// What a pwsh that reported nothing said about itself.
fn failure(ran: &gate::Ran) -> String {
    let said = ran
        .err
        .lines()
        .chain(ran.out.lines())
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string());
    match said {
        Some(line) => format!("pwsh exited with {}: {line}", code(ran)),
        None => format!("pwsh exited with {}", code(ran)),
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
        let Some(file) = one.get("ScriptName").and_then(|f| f.as_str()) else {
            continue;
        };
        let Some(message) = one.get("Message").and_then(|m| m.as_str()) else {
            continue;
        };
        let line = one
            .get("Line")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1) as usize;
        let level = one
            .get("Severity")
            .and_then(|l| l.as_str())
            .unwrap_or("Warning");
        let list = if matches!(level, "Error" | "ParseError") {
            &mut faults
        } else {
            &mut warns
        };
        list.push(Fault {
            file: view::rel(root, Path::new(file)),
            line,
            message: message.trim().to_string(),
            helps: Vec::new(),
        });
    }
    (faults, warns)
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
