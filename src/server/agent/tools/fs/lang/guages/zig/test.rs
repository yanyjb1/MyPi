// The Zig test support: runs exactly the `test "..."` blocks touched by a batch via `zig test --test-filter`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::check::{named, parse_diagnostics, split_location, title, unit};
use super::outline::shape;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::verdict::{Fault, Verdict};
use crate::server::agent::tools::fs::lang::{Line, Table, Tests};

// What this language owes the tools as test support.
pub(crate) const TESTS: Tests = Tests {
    unit,
    title,
    find,
    run,
};

// The tests this file declares on the given 1-based line ranges, by test name.
fn find(_path: &Path, _text: &str, table: &Table, ranges: &[(usize, usize)]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (at, line) in table.pieces() {
        let Some(name) = test_name(line) else {
            continue;
        };
        let last = table.end(at).unwrap_or(at);
        let hit = ranges
            .iter()
            .any(|(from, to)| at < *to && *from <= last + 1);
        if hit && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn test_name(line: &Line) -> Option<String> {
    if shape(line) != Some("test") {
        return None;
    }
    let exact = line.exact.as_deref()?.trim();
    let rest = exact.strip_prefix("test")?.trim_start();
    if let Some(after) = rest.strip_prefix('"') {
        let end = after.find('"')?;
        let name = &after[..end];
        return (!name.is_empty()).then(|| name.to_string());
    }
    let ident: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!ident.is_empty()).then_some(ident)
}

fn run(root: &Path, files: &[PathBuf], names: &[String], stop: &Arc<Stop>) -> Verdict {
    if names.is_empty() {
        return Verdict::Unchecked("no test was named".to_string());
    }
    let Some(bin) = gate::program("zig") else {
        return Verdict::Unchecked(
            "zig was found neither beside this executable nor on PATH".to_string(),
        );
    };

    let targets: Vec<&PathBuf> = files
        .iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("zig") && p.is_file())
        .collect();
    if targets.is_empty() {
        return Verdict::Unchecked("no zig file to test".to_string());
    }

    let mut passed = 0usize;
    let mut faults: Vec<Fault> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    for file in targets {
        let mut cmd = Command::new(&bin);
        cmd.args(["test", "--color", "off"]).arg(file);
        for name in names {
            cmd.args(["--test-filter", name]);
        }
        cmd.current_dir(root);
        let ran = match gate::run(cmd, None, stop) {
            Ok(ran) if ran.stopped => return Verdict::Unchecked("the turn was stopped".to_string()),
            Ok(ran) => ran,
            Err(_) => return Verdict::Unchecked("zig test did not run".to_string()),
        };

        let combined = format!("{}\n{}", ran.out, ran.err);
        if ran.code == Some(0) {
            passed += count_passed(&combined).max(1);
            continue;
        }

        let compile = parse_diagnostics(root, root, &ran.err);
        if !compile.is_empty() {
            faults.extend(compile);
            notes.push("the tests do not compile".to_string());
            continue;
        }

        let failed = parse_failures(root, file, &combined);
        if !failed.is_empty() {
            notes.push(format!("{} failed", failed.len()));
            faults.extend(failed);
        } else {
            notes.push("zig test failed".to_string());
            faults.push(Fault {
                file: view::rel(root, file),
                line: 1,
                message: first_meaningful_line(&combined)
                    .unwrap_or("zig test exited with failure")
                    .to_string(),
                helps: Vec::new(),
            });
        }
    }

    if !faults.is_empty() {
        return Verdict::Failed {
            faults,
            summary: notes.join("; "),
        };
    }
    if passed > 0 {
        return Verdict::Passed {
            ran: passed,
            note: None,
        };
    }
    Verdict::Unchecked("nothing ran".to_string())
}

fn count_passed(output: &str) -> usize {
    for line in output.lines().rev() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("All ")
            && let Some(num) = rest.split_whitespace().next()
            && let Ok(n) = num.parse::<usize>()
        {
            return n;
        }
        if let Some((head, _)) = t.split_once(" passed;")
            && let Ok(n) = head.trim().parse::<usize>()
        {
            return n;
        }
    }
    0
}

fn parse_failures(root: &Path, file: &Path, output: &str) -> Vec<Fault> {
    let mut out: Vec<Fault> = Vec::new();
    let lines: Vec<&str> = output.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some((head, reason)) = trimmed.split_once("...FAIL") {
            let test_label = head
                .split_whitespace()
                .skip(1)
                .collect::<Vec<_>>()
                .join(" ");
            let reason = reason.trim();
            let detail = if i > 0
                && !lines[i - 1].trim().is_empty()
                && !lines[i - 1].contains("...OK")
                && !lines[i - 1].contains("...FAIL")
            {
                Some(lines[i - 1].trim())
            } else {
                None
            };

            let mut place: Option<(String, usize)> = None;
            let mut j = i + 1;
            while j < lines.len() {
                let cur = lines[j].trim();
                if cur.contains("...FAIL")
                    || cur.contains("...OK")
                    || cur.contains(" passed;")
                    || cur.starts_with("error: the following test command failed")
                {
                    break;
                }
                if let Some((loc_file, loc_line, _)) = split_location(cur) {
                    let candidate = named(root, root, &loc_file);
                    // Prefer frames inside the project over `/usr/lib/zig/std/...`.
                    let in_project = !loc_file.contains("/std/");
                    if place.is_none() || in_project {
                        place = Some((candidate, loc_line));
                        if in_project {
                            break;
                        }
                    }
                }
                j += 1;
            }

            let (fault_file, fault_line) =
                place.unwrap_or_else(|| (view::rel(root, file), 1));
            let msg = match detail {
                Some(d) => format!("{test_label}: {reason} ({d})"),
                None => format!("{test_label}: {reason}"),
            };
            out.push(Fault {
                file: fault_file,
                line: fault_line,
                message: msg,
                helps: Vec::new(),
            });
        }
        i += 1;
    }
    out
}

fn first_meaningful_line(output: &str) -> Option<&str> {
    output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("error: the following"))
}
