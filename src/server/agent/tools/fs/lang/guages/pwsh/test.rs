// The PowerShell test support: the Pester `It` blocks a batch just wrote, run by name in the folder that holds them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::check::{program, title, unit};
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::verdict::{Fault, Verdict};
use crate::server::agent::tools::fs::lang::{Table, Tests};

// What this language owes the tools as test support.
pub(crate) const TESTS: Tests = Tests {
    unit,
    title,
    find,
    run,
};

// The script that runs one file's tests filtered to the names this batch wrote: the file and its names arrive as one JSON object on stdin, and every result leaves as one compressed JSON array.
const PESTER: &str = "Import-Module Pester -ErrorAction Stop\n\
$p = [Console]::In.ReadToEnd() | ConvertFrom-Json\n\
$cfg = New-PesterConfiguration\n\
$cfg.Run.Path = $p.file\n\
$cfg.Run.PassThru = $true\n\
$cfg.Output.Verbosity = 'None'\n\
if ($p.names.Count -gt 0) { $cfg.Filter.FullName = @($p.names | ForEach-Object { \"*$_*\" }) }\n\
$r = Invoke-Pester -Configuration $cfg\n\
$o = @($r.Tests | ForEach-Object { [pscustomobject]@{ Result = [string]$_.Result; Name = [string]$_.ExpandedName; Message = $(if ($_.ErrorRecord) { [string]$_.ErrorRecord.Exception.Message } else { '' }); Line = $_.ScriptBlock.StartPosition.StartLine } })\n\
ConvertTo-Json -InputObject $o -Depth 3 -Compress";

// The tests this text declares on the given 1-based line ranges, by `It` name.
fn find(_path: &Path, text: &str, _table: &Table, ranges: &[(usize, usize)]) -> Vec<String> {
    let read = super::outline::read(text);
    let code = read.code;
    let mut before: Vec<i64> = Vec::with_capacity(code.len());
    let mut depth = 0i64;
    for line in &code {
        before.push(depth);
        for ch in line.chars() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
    }
    let raw: Vec<&str> = text.lines().collect();
    let mut names: Vec<String> = Vec::new();
    for (at, code_line) in code.iter().enumerate() {
        // The name lives in a quoted string the scan blanks, so it is read from the raw line, and the code line only tells a real `It` head from a commented one.
        let head = raw.get(at).copied().unwrap_or("");
        let Some(name) = code_head(code_line).then(|| it_name(head)).flatten() else {
            continue;
        };
        let start = before[at];
        let last = close_of(&before, &code, at, start);
        let hit = ranges
            .iter()
            .any(|(from, to)| at < *to && *from <= last + 1);
        if hit && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

// The line an `It` block that opened at `at` closes on: the first later line that closes a brace back to the opener's own depth.
fn close_of(before: &[i64], code: &[String], at: usize, start: i64) -> usize {
    let mut line = at + 1;
    while let Some(text) = code.get(line) {
        if before[line] == start + 1 && text.contains('}') {
            return line;
        }
        line += 1;
    }
    at
}

// Whether a line of blanked code still spells an `It` head: a commented-out `It` leaves no letters behind.
fn code_head(code: &str) -> bool {
    let text = code.trim_start();
    text.len() >= 2
        && text[..2].eq_ignore_ascii_case("it")
        && text[2..].starts_with([' ', '\t', '('])
}

// The name an `It` head carries, when the line opens one: `It 'name' { … }`, `It "name" -TestCases …`.
fn it_name(line: &str) -> Option<String> {
    let text = line.trim_start();
    let rest = strip_word(text, "it")?;
    let rest = rest.trim_start();
    let quote = rest.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let body = &rest[1..];
    let name: String = body.chars().take_while(|c| *c != quote).collect();
    (!name.is_empty()).then_some(name)
}

// The text after one leading keyword, when the keyword stands whole at the head of the line.
fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len())?;
    head.eq_ignore_ascii_case(word)
        .then(|| &text[word.len()..])
        .filter(|rest| rest.starts_with([' ', '\t', '(']))
}

// Run exactly these tests in one unit, one file at a time.
fn run(root: &Path, files: &[PathBuf], names: &[String], stop: &Arc<Stop>) -> Verdict {
    if names.is_empty() {
        return Verdict::Unchecked("no test was named".to_string());
    }
    let Some(bin) = program("pwsh") else {
        return Verdict::Unchecked(
            "pwsh was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let mut ran = 0usize;
    let mut faults: Vec<Fault> = Vec::new();
    let mut note: Option<String> = None;
    for file in files {
        match one(&bin, root, file, names, stop) {
            Verdict::Unchecked(said) => note = Some(said),
            Verdict::Passed { ran: count, .. } => ran += count,
            Verdict::Failed {
                faults: landed,
                summary,
            } => {
                faults.extend(landed);
                note = Some(summary);
            }
        }
    }
    if !faults.is_empty() {
        return Verdict::Failed {
            faults,
            summary: note.unwrap_or_else(|| "the tests failed".to_string()),
        };
    }
    if ran > 0 {
        return Verdict::Passed { ran, note };
    }
    Verdict::Unchecked(note.unwrap_or_else(|| "nothing ran".to_string()))
}

// One file's turn: run its tests filtered to the names, and read the results.
fn one(bin: &Path, root: &Path, file: &Path, names: &[String], stop: &Arc<Stop>) -> Verdict {
    let mut cmd = Command::new(bin);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", PESTER]);
    // The file and its names go down stdin as one JSON object, since a trailing argument never reaches `$args` under `-Command`.
    let payload = serde_json::json!({ "file": file.display().to_string(), "names": names });
    let ran = match gate::run(cmd, Some(payload.to_string().as_bytes()), stop) {
        Ok(ran) if ran.stopped => return Verdict::Unchecked("the turn was stopped".to_string()),
        Ok(ran) => ran,
        Err(_) => return Verdict::Unchecked("pwsh did not run".to_string()),
    };
    if ran.code != Some(0) && ran.out.trim().is_empty() {
        return Verdict::Unchecked(said(&ran));
    }
    outcome(root, file, &ran.out)
}

// What one Pester run said: how many passed, and one fault per test that failed.
fn outcome(root: &Path, file: &Path, out: &str) -> Verdict {
    let Ok(report) = serde_json::from_str::<serde_json::Value>(out.trim()) else {
        return Verdict::Unchecked("Pester gave no readable report".to_string());
    };
    let Some(found) = report.as_array() else {
        return Verdict::Unchecked("Pester gave no readable report".to_string());
    };
    let shown = view::rel(root, file);
    let mut passed = 0usize;
    let mut faults: Vec<Fault> = Vec::new();
    for one in found {
        let result = one.get("Result").and_then(|r| r.as_str()).unwrap_or("");
        let name = one.get("Name").and_then(|n| n.as_str()).unwrap_or("");
        let line = one
            .get("Line")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1) as usize;
        if result.eq_ignore_ascii_case("Passed") {
            passed += 1;
        } else if result.eq_ignore_ascii_case("Failed") {
            let said = one.get("Message").and_then(|m| m.as_str()).unwrap_or("");
            faults.push(Fault {
                file: shown.clone(),
                line,
                message: format!("{name}: {}", said.trim()),
                helps: Vec::new(),
            });
        }
    }
    if !faults.is_empty() {
        let summary = format!("{} failed", faults.len());
        return Verdict::Failed { faults, summary };
    }
    if passed > 0 {
        return Verdict::Passed {
            ran: passed,
            note: None,
        };
    }
    Verdict::Unchecked("nothing ran".to_string())
}

// What a pwsh that reported nothing said about itself.
fn said(ran: &gate::Ran) -> String {
    ran.err
        .lines()
        .chain(ran.out.lines())
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string())
        .unwrap_or_else(|| "pwsh exited without a report".to_string())
}
