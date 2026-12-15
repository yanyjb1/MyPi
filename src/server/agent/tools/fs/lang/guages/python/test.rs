// The Python test support: the pytest functions a batch just wrote, run by their own node paths.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::check::{title, unit};
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::verdict::{Fault, Verdict};
use crate::server::agent::tools::fs::lang::{Table, Tests, shape};

// What this language owes the tools as test support.
pub(crate) const TESTS: Tests = Tests {
    unit,
    title,
    find,
    run,
};

// Whether this file follows pytest's default test file naming (`test_*.py` or `*_test.py`).
fn is_test_file(path: &Path) -> bool {
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext == "py")
    {
        return false;
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem.starts_with("test_") || stem.ends_with("_test"))
}

// The tests this text declares on the given 1-based line ranges, by the node name pytest gives them.
fn find(path: &Path, _text: &str, table: &Table, ranges: &[(usize, usize)]) -> Vec<String> {
    if !is_test_file(path) {
        return Vec::new();
    }
    let mut names: Vec<String> = Vec::new();
    for (at, line) in table.pieces() {
        let Some(called) = test_name(line, shape(table, line)) else {
            continue;
        };
        let last = table.end(at).unwrap_or(at);
        let hit = ranges
            .iter()
            .any(|(from, to)| at < *to && *from <= last + 1);
        if !hit {
            continue;
        }
        let name = match class_of(table, at) {
            Some(class) => format!("{class}::{called}"),
            None => called,
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

// The function name a piece binds, when it is a test.
fn test_name(
    line: &crate::server::agent::tools::fs::lang::Line,
    kind: Option<&str>,
) -> Option<String> {
    if kind != Some("def") {
        return None;
    }
    let exact = line.exact.as_deref()?;
    let rest = exact
        .strip_prefix("async def ")
        .or_else(|| exact.strip_prefix("def "))?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (name == "test" || name.starts_with("test_")).then_some(name)
}

// The innermost test class this line sits in, when that class's name begins with `Test`.
fn class_of(table: &Table, at: usize) -> Option<String> {
    let mut inner: Option<(usize, &str)> = None;
    for (open, line) in table.pieces() {
        if shape(table, line) != Some("class") || open >= at {
            continue;
        }
        let Some(end) = table.end(open) else {
            continue;
        };
        if end < at {
            continue;
        }
        if let Some(exact) = line.exact.as_deref()
            && inner.is_none_or(|(best, _)| open > best)
        {
            inner = Some((open, exact));
        }
    }
    let (_, exact) = inner?;
    let rest = exact.strip_prefix("class ")?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    name.starts_with("Test").then_some(name)
}

// Run exactly these tests: pytest answers to a node path, and a parameterized function runs all of its own cases under one name.
fn run(root: &Path, files: &[PathBuf], names: &[String], stop: &Arc<Stop>) -> Verdict {
    if names.is_empty() {
        return Verdict::Unchecked("no test was named".to_string());
    }
    let mut ids: Vec<String> = Vec::new();
    for file in files {
        if !file
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext, "py" | "pyi"))
        {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let table = crate::server::agent::tools::fs::lang::table(file, &text);
        let known = find(file, &text, &table, &[(1, text.lines().count().max(1))]);
        let rel = view::rel(root, file);
        for name in names {
            if known.iter().any(|held| held == name) {
                let id = format!("{rel}::{name}");
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    if ids.is_empty() {
        return Verdict::Unchecked(format!(
            "the project declares no test named {}",
            names.join(", ")
        ));
    }
    let Some(bin) = gate::program("pytest") else {
        return Verdict::Unchecked(
            "pytest was not found beside this executable or on PATH".to_string(),
        );
    };
    let mut cmd = Command::new(bin);
    cmd.args(&ids)
        .args(["--tb=short", "-q", "--no-header", "-p", "no:cacheprovider"])
        .current_dir(root);
    let ran = match gate::run(cmd, None, stop) {
        Ok(ran) if ran.stopped => return Verdict::Unchecked("the turn was stopped".to_string()),
        Ok(ran) => ran,
        Err(_) => return Verdict::Unchecked("pytest did not run".to_string()),
    };
    outcome(root, files, &ran.out, &ran.err)
}

// What one pytest run said: how many passed, and one fault per failed node.
fn outcome(root: &Path, files: &[PathBuf], out: &str, err: &str) -> Verdict {
    let mut faults: Vec<Fault> = Vec::new();
    let mut summary = String::new();
    let mut passed = 0usize;
    let body: Vec<&str> = out.lines().chain(err.lines()).collect();
    // Every `path:line: in name` line a short traceback leaves behind, keyed by the bare function name a `FAILED` row also carries.
    let places = spots(&body);
    for line in &body {
        let line = line.trim();
        if let Some(rest) = line
            .strip_prefix("FAILED ")
            .or_else(|| line.strip_prefix("ERROR "))
        {
            faults.push(fault_of(root, files, rest, &places));
            continue;
        }
        let plain = line.trim_matches('=').trim();
        if is_summary(plain) {
            summary = plain.to_string();
        }
    }
    if let Some(at) = summary.find(" passed") {
        let digits: String = summary[..at]
            .chars()
            .rev()
            .take_while(char::is_ascii_digit)
            .collect::<Vec<char>>()
            .into_iter()
            .rev()
            .collect();
        passed = digits.parse().unwrap_or(0);
    }
    if !faults.is_empty() {
        return Verdict::Failed { faults, summary };
    }
    if passed > 0 {
        return Verdict::Passed {
            ran: passed,
            note: None,
        };
    }
    Verdict::Unchecked(if summary.is_empty() {
        "nothing ran".to_string()
    } else {
        format!("{summary} — nothing ran")
    })
}

// Whether a line is pytest's final summary (works both with and without `====` under `-q`).
fn is_summary(plain: &str) -> bool {
    let has_count = plain.contains(" passed")
        || plain.contains(" failed")
        || plain.contains(" error")
        || plain.contains(" skipped")
        || plain.contains(" deselected");
    has_count && plain.contains(" in ") && (plain.ends_with('s') || plain.ends_with(')'))
}

// Every failure's own line, from the `path:line: in name` rows a short traceback prints.
fn spots(body: &[&str]) -> Vec<(String, String, usize)> {
    let mut out: Vec<(String, String, usize)> = Vec::new();
    for line in body {
        let line = line.trim();
        let Some((place, said)) = line.rsplit_once(": in ") else {
            continue;
        };
        let Some((file, number)) = place.rsplit_once(':') else {
            continue;
        };
        let Ok(number) = number.parse::<usize>() else {
            continue;
        };
        let name = said.split(['(', '[']).next().unwrap_or(said).trim();
        if name.is_empty() {
            continue;
        }
        out.push((file.to_string(), name.to_string(), number));
    }
    out
}

// One `FAILED/ERROR path::name - message` line as a fault, hung on the file the node names.
fn fault_of(
    root: &Path,
    files: &[PathBuf],
    rest: &str,
    places: &[(String, String, usize)],
) -> Fault {
    let (node, said) = match rest.split_once(" - ") {
        Some((node, said)) => (node.trim(), said.trim().to_string()),
        None => (rest.trim(), "the test failed".to_string()),
    };
    let path = node.split("::").next().unwrap_or(node);
    let named = root.join(path);
    let fallback = files
        .first()
        .map(|one| view::rel(root, one))
        .unwrap_or_default();
    let file = if named.is_file() {
        view::rel(root, &named)
    } else {
        fallback
    };
    // A parameterized case carries its own `[id]`; the traceback names the bare function.
    let short = node.rsplit("::").next().unwrap_or(node);
    let bare = short.split('[').next().unwrap_or(short);
    let line = places
        .iter()
        .find(|(spot_file, name, _)| {
            name == bare
                && (spot_file == &file
                    || spot_file.ends_with(&file)
                    || file.ends_with(spot_file.as_str()))
        })
        .or_else(|| places.iter().find(|(_, name, _)| name == bare))
        .map_or(1, |(_, _, line)| *line);
    Fault {
        file,
        line,
        message: format!("{short}: {said}"),
        helps: Vec::new(),
    }
}
