// The Typst check: typst compiles the written files after a batch, and its short diagnostics become the faults a report draws.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::Checker;
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::verdict::{Check, Fault};
use crate::server::agent::tools::workspace::canonicalize_lenient;

// What this language owes the tools as a checker.
pub(crate) const CHECKER: Checker = Checker {
    unit,
    title,
    shown: view::rel,
    run,
};

// The unit this file belongs to: the folder holding it, since typst names no source directory.
pub(super) fn unit(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_path_buf)
}

// The folder's own name, which is all a compilation is known by.
pub(super) fn title(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// What one compile answered: its errors and its warnings, or a turn that was stopped.
enum Ran {
    Done(Vec<Fault>, Vec<Fault>),
    Quit,
}

// One folder's turn: every typ file this batch wrote is compiled on its own, and the first error typst stops at per file is read. A batch checks once, and only the turn's stop ends it.
fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let Some(bin) = program("typst") else {
        return Check::Unchecked(
            "typst was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let mut faults: Vec<Fault> = Vec::new();
    let mut warns: Vec<Fault> = Vec::new();
    let mut ran = false;
    for file in touched {
        if !is_typ(file) {
            continue;
        }
        match one(&bin, root, file, stop) {
            Ran::Quit => return Check::Unchecked("the turn was stopped".to_string()),
            Ran::Done(found, said) => {
                ran = true;
                faults.extend(found);
                warns.extend(said);
            }
        }
    }
    faults.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    warns.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    if !ran || (faults.is_empty() && warns.is_empty()) {
        return Check::Clean;
    }
    Check::Faults { faults, warns }
}

// One file's turn through the compiler. The PDF it would render is thrown away: this tool never writes into the tree.
fn one(bin: &Path, root: &Path, file: &Path, stop: &Arc<Stop>) -> Ran {
    let project = project_root(root);
    let input = file.strip_prefix(root).unwrap_or(file);
    let mut cmd = Command::new(bin);
    cmd.args(["compile", "--diagnostic-format", "short", "--root"])
        .arg(&project)
        .arg(input)
        .arg(discard())
        .args(["-f", "pdf"])
        .current_dir(root);
    let Ok(ran) = gate::run(cmd, None, stop) else {
        return Ran::Done(Vec::new(), Vec::new());
    };
    if ran.stopped {
        return Ran::Quit;
    }
    reported(root, &ran.err)
}

// Every diagnostic typst wrote on its error stream, in the short `path:line:col: level: message` form.
fn reported(root: &Path, err: &str) -> Ran {
    let mut faults: Vec<Fault> = Vec::new();
    let mut warns: Vec<Fault> = Vec::new();
    for line in err.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((file, number, level, message)) = diagnose(line) else {
            continue;
        };
        let fault = Fault {
            file: view::rel(root, &named(root, &file)),
            line: number,
            message,
            helps: Vec::new(),
        };
        if level == "error" {
            faults.push(fault);
        } else {
            warns.push(fault);
        }
    }
    Ran::Done(faults, warns)
}

// One short diagnostic split into the file it names, the line, the level and the words. The head is `path:line:col`, its file possibly carrying a drive colon.
fn diagnose(line: &str) -> Option<(String, usize, String, String)> {
    let (head, level, message) = if let Some((head, said)) = line.split_once(": error: ") {
        (head, "error", said)
    } else if let Some((head, said)) = line.split_once(": warning: ") {
        (head, "warning", said)
    } else {
        return None;
    };
    let mut parts = head.rsplitn(3, ':');
    let last = parts.next()?;
    let middle = parts.next()?;
    let file = match parts.next() {
        Some(path) => (path.to_string(), middle.parse::<usize>().ok()?),
        None => (middle.to_string(), last.parse::<usize>().ok()?),
    };
    Some((
        file.0,
        file.1,
        level.to_string(),
        message.trim().to_string(),
    ))
}

// A path a diagnostic named, as a path: absolute as given, else resolved against the folder the compile ran in.
fn named(root: &Path, file: &str) -> PathBuf {
    let path = Path::new(file);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

// Whether a path is one of this language's files.
fn is_typ(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("typ")
}

// Where a compiled PDF is thrown away, on either platform.
fn discard() -> &'static str {
    if cfg!(windows) { "NUL" } else { "/dev/null" }
}

// The root a compile is locked to: the nearest ancestor holding a `.git`, else the folder itself. Typst refuses an import that climbs above its root, so the root must stand at the repository, not the file's own folder.
fn project_root(root: &Path) -> PathBuf {
    let dir = canonicalize_lenient(root);
    dir.ancestors()
        .find(|at| at.join(".git").exists())
        .map_or_else(|| dir.clone(), Path::to_path_buf)
}

// A program of the toolchain: beside this executable first, then whatever PATH holds; `None` when neither has one.
pub(super) fn program(name: &str) -> Option<PathBuf> {
    let beside = gate::beside(name);
    if beside.is_file() {
        return Some(beside);
    }
    on_path(name)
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
