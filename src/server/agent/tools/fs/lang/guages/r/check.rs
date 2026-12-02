// The R check: lintr lints the files a batch just wrote, one Rscript run over a project.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::parse::program;
use super::test::{title, unit};
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::verdict::{Check, Fault};
use crate::server::agent::tools::fs::lang::Checker;

// What this language owes the tools as a checker.
pub(crate) const CHECKER: Checker = Checker {
    unit,
    title,
    shown: view::rel,
    run,
};

// The driver: lintr lints the files handed as arguments and prints one tab-separated row per finding. A run with no lintr says so and stops. An error is a fault, every other finding a warning, since a linter's style notes are not what a batch must answer for.
const DRIVER: &str = r#"
args <- commandArgs(trailingOnly = TRUE)
if (length(args) == 0) quit(save = "no", status = 0)
if (!requireNamespace("lintr", quietly = TRUE)) {
  cat("NOLINTR\n")
  quit(save = "no", status = 0)
}
for (f in args) {
  res <- try(lintr::lint(f), silent = TRUE)
  if (inherits(res, "try-error")) {
    cat(sprintf("FAULT\t%s\t1\t%s\t\n", f, gsub("[\r\n\t]+", " ", as.character(res))))
    next
  }
  for (l in res) {
    kind <- if (identical(l$type, "error")) "FAULT" else "WARN"
    linter <- if (is.null(l$linter)) "" else l$linter
    cat(sprintf("%s\t%s\t%d\t%s\t%s\n", kind, l$filename, l$line_number, gsub("[\r\n\t]+", " ", l$message), gsub("[\r\n\t]+", " ", linter)))
  }
}
"#;

// Lint the files this batch wrote. No deadline: a batch checks once, and only the turn's stop ends it.
fn run(root: &Path, touched: &[PathBuf], stop: &Arc<Stop>) -> Check {
    let files: Vec<&PathBuf> = touched.iter().filter(|path| is_r(path)).collect();
    if files.is_empty() {
        return Check::Clean;
    }
    let Some(bin) = program("Rscript") else {
        return Check::Unchecked(
            "Rscript was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let mut cmd = Command::new(bin);
    cmd.arg("-").args(&files).current_dir(root);
    let ran = match gate::run(cmd, Some(DRIVER.as_bytes()), stop) {
        Ok(ran) if ran.stopped => return Check::Unchecked("the turn was stopped".to_string()),
        Ok(ran) => ran,
        Err(_) => return Check::Unchecked("Rscript did not run".to_string()),
    };
    if ran.out.lines().any(|line| line.trim() == "NOLINTR") {
        return Check::Unchecked("lintr is not installed for Rscript".to_string());
    }
    verdict(root, &ran.out, &ran.err)
}

// What one lint run said: every finding a fault or a warning, in lintr's own order. A run that printed nothing but a complaining Rscript is no clean bill.
fn verdict(root: &Path, out: &str, err: &str) -> Check {
    let mut faults: Vec<Fault> = Vec::new();
    let mut warns: Vec<Fault> = Vec::new();
    for line in out.lines() {
        let mut parts = line.splitn(5, '\t');
        let Some(kind) = parts.next() else {
            continue;
        };
        let named = parts.next().unwrap_or("");
        let at = parts.next().unwrap_or("").parse().unwrap_or(1);
        let message = parts.next().unwrap_or("").trim().to_string();
        let linter = parts.next().unwrap_or("").trim();
        let said = if linter.is_empty() {
            message
        } else {
            format!("{message} [{linter}]")
        };
        let fault = Fault {
            file: view::rel(root, Path::new(named)),
            line: at,
            message: said,
            helps: Vec::new(),
        };
        match kind {
            "FAULT" => faults.push(fault),
            "WARN" => warns.push(fault),
            _ => {}
        }
    }
    if faults.is_empty() && warns.is_empty() {
        return match err.lines().find(|line| !line.trim().is_empty()) {
            Some(line) => Check::Unchecked(line.trim().to_string()),
            None => Check::Clean,
        };
    }
    Check::Faults { faults, warns }
}

fn is_r(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| matches!(ext, "R" | "r"))
}
