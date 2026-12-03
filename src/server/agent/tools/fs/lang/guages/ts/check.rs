// The TypeScript check: the project's own tsc answers for its types and biome for its lint. A judge that is absent is not asked, and says nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::Checker;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::verdict::{Check, Fault};

use super::graph::project_root;

// What this language owes the tools as a checker.
pub(crate) const CHECKER: Checker = Checker {
    unit,
    title,
    shown: view::rel,
    run,
};

// The project a file belongs to: the nearest directory above it holding a manifest.
pub(super) fn unit(path: &Path) -> Option<PathBuf> {
    project_root(path, &Loader::new())
}

// What a report calls that project.
pub(super) fn title(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ts".to_string())
}

// One project's turn. The type check's findings are errors and the linter's are warnings; a judge that is not installed takes no part.
fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let loader = Loader::new();
    let types = types(root, touched, stop, &loader);
    let lint = lint(root, touched, stop, &loader);
    let faults = match &types {
        Some(Check::Faults { faults, .. }) => faults.clone(),
        _ => Vec::new(),
    };
    let warns = lint.clone().unwrap_or_default();
    if !faults.is_empty() || !warns.is_empty() {
        return Check::Faults { faults, warns };
    }
    match &types {
        Some(Check::Unchecked(why)) => Check::Unchecked(why.clone()),
        _ if types.is_some() || lint.is_some() => Check::Clean,
        _ => Check::Unchecked(format!(
            "neither {} nor biome is installed",
            compiler(root).display()
        )),
    }
}

// Where this project's own compiler stands.
fn compiler(root: &Path) -> PathBuf {
    root.join("node_modules/typescript/bin/tsc")
}

// The type check's own answer: tsc over the project, its diagnostics as errors. A project that names no configuration is checked from the files this batch wrote. `None` when no tsc is there to ask.
fn types(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>, loader: &Loader) -> Option<Check> {
    let compiler = compiler(root);
    let node = node()?;
    if !loader.is_file(&compiler) {
        return None;
    }
    let mut cmd = Command::new(node);
    cmd.arg(&compiler).arg("--noEmit");
    if loader.is_file(&root.join("tsconfig.json")) {
        cmd.arg("-p").arg(root);
    } else {
        cmd.args(touched);
    }
    cmd.current_dir(root);
    let Ok(ran) = gate::run(cmd, None, stop) else {
        return None;
    };
    if ran.stopped {
        return Some(Check::Unchecked("the turn was stopped".to_string()));
    }
    let mut faults: Vec<Fault> = ran
        .out
        .lines()
        .chain(ran.err.lines())
        .filter_map(|raw| diagnostic(root, raw))
        .collect();
    faults.sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
    faults.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    if !faults.is_empty() {
        return Some(Check::Faults {
            faults,
            warns: Vec::new(),
        });
    }
    if ran.code == Some(0) {
        return Some(Check::Clean);
    }
    Some(Check::Unchecked(said(&ran)))
}

// One tsc line as a fault: `src/a.ts(12,5): error TS2322: …`. A line with no position, and a note tsc hangs under a fault, are no fault of their own.
fn diagnostic(root: &Path, raw: &str) -> Option<Fault> {
    let text = raw.trim();
    let open = text.find('(')?;
    let close = text.find(')')?;
    if close <= open {
        return None;
    }
    let line: usize = text[open + 1..close]
        .split(',')
        .next()?
        .trim()
        .parse()
        .ok()?;
    let rest = text[close + 1..].trim_start();
    let message = rest.strip_prefix(':').map_or(rest, str::trim_start);
    if !message.starts_with("error TS") {
        return None;
    }
    Some(Fault {
        file: view::rel(root, Path::new(&text[..open])),
        line,
        message: message.to_string(),
        helps: Vec::new(),
    })
}

// The linter's warnings, when biome is there to speak. `None` when it is not installed at all.
fn lint(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>, loader: &Loader) -> Option<Vec<Fault>> {
    let binary = super::parse::biome();
    if !binary.is_file() {
        return None;
    }
    if touched.is_empty() {
        return Some(Vec::new());
    }
    // The files are named the way the configuration expects them: relative to the root it was read from.
    let config = super::parse::config(touched[0].as_path(), loader);
    let base = config.clone().unwrap_or_else(|| root.to_path_buf());
    let names: Vec<PathBuf> = touched
        .iter()
        .map(|file| {
            file.strip_prefix(&base)
                .map_or_else(|_| file.clone(), Path::to_path_buf)
        })
        .collect();
    let mut cmd = Command::new(binary);
    cmd.arg("lint").arg("--reporter=json").args(&names);
    cmd.current_dir(&base);
    if let Some(config) = &config {
        cmd.arg(format!("--config-path={}", config.display()));
    }
    let ran = gate::run(cmd, None, stop).ok()?;
    if ran.stopped {
        return Some(Vec::new());
    }
    // A path the configuration excludes is echoed back at a clean exit with no finding at all, so its silence is not a clean bill.
    if super::parse::ignored(&ran.err) {
        return Some(vec![Fault {
            file: view::rel(root, &touched[0]),
            line: 1,
            message: "biome skipped these files: the configuration does not include them"
                .to_string(),
            helps: Vec::new(),
        }]);
    }
    let Ok(report) = serde_json::from_str::<serde_json::Value>(ran.out.trim()) else {
        return Some(Vec::new());
    };
    let mut out: Vec<Fault> = report
        .get("diagnostics")
        .and_then(|d| d.as_array())
        .into_iter()
        .flatten()
        .filter_map(|one| (super::parse::biome_fault)(root, &base, one))
        .collect();
    out.sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
    out.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    Some(out)
}

// What a tsc that printed no diagnostic said about itself.
fn said(ran: &gate::Ran) -> String {
    ran.out
        .lines()
        .chain(ran.err.lines())
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string())
        .unwrap_or_else(|| "tsc exited without a word".to_string())
}

// The node this project runs on: beside this executable first, then whatever PATH holds.
pub(super) fn node() -> Option<PathBuf> {
    let near = gate::beside("node");
    if near.is_file() {
        return Some(near);
    }
    let named = if cfg!(windows) { "node.exe" } else { "node" };
    std::env::var_os("PATH").and_then(|dirs| {
        std::env::split_paths(&dirs)
            .map(|dir| dir.join(named))
            .find(|candidate| candidate.is_file())
    })
}
