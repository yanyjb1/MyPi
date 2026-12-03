// The TypeScript test support: the `it` and `test` blocks a batch just wrote, run by the node runtime that owns them, filtered to their own names.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use super::check::{node, title, unit};
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::verdict::{Fault, Verdict};
use crate::server::agent::tools::fs::lang::{Table, Tests};

// What this language owes the tools as test support.
pub(crate) const TESTS: Tests = Tests {
    unit,
    title,
    find,
    run,
};

// The test heads this language knows, as the runtime itself spells them.
const HEADS: &[&str] = &["it", "test", "specify"];

// The tests this text declares inside those 1-based line ranges, by name.
fn find(_path: &Path, text: &str, _table: &Table, ranges: &[(usize, usize)]) -> Vec<String> {
    let code = super::outline::read(text).code;
    let before = depths(&code);
    let raw: Vec<&str> = text.lines().collect();
    let mut names: Vec<String> = Vec::new();
    for (at, line) in code.iter().enumerate() {
        if !head(line) {
            continue;
        }
        // The name lives in a quoted string the scan blanks, so it is read from the file's own line.
        let Some(name) = declared(raw.get(at).copied().unwrap_or("")) else {
            continue;
        };
        let last = close_of(&before, &code, at);
        let hit = ranges
            .iter()
            .any(|(from, to)| at < *to && *from <= last + 1);
        if hit && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

// The brace depth of every line, counted before that line's own braces open.
fn depths(code: &[String]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(code.len());
    let mut held = 0i64;
    for line in code {
        out.push(held);
        for ch in line.chars() {
            match ch {
                '{' => held += 1,
                '}' => held -= 1,
                _ => {}
            }
        }
    }
    out
}

// Whether a line of blanked code still spells a test head: `it(`, `test(`, `it.only(`. A commented-out head leaves no letters behind.
fn head(code: &str) -> bool {
    let text = code.trim_start();
    let word: String = text.chars().take_while(|c| c.is_alphanumeric()).collect();
    if !HEADS.contains(&word.as_str()) {
        return false;
    }
    let rest = text[word.len()..].trim_start();
    let rest = [".only", ".skip", ".concurrent"]
        .iter()
        .find_map(|tail| rest.strip_prefix(tail))
        .map_or(rest, str::trim_start);
    rest.starts_with('(')
}

// The name a test head carries, as the file's own line writes it.
fn declared(line: &str) -> Option<String> {
    let open = line.find('(')?;
    let rest = line[open + 1..].trim_start();
    let quote = rest
        .chars()
        .next()
        .filter(|c| *c == '\'' || *c == '"' || *c == '`')?;
    let name: String = rest[1..].chars().take_while(|c| *c != quote).collect();
    (!name.is_empty()).then_some(name)
}

// The line a test block that opened at `at` closes on: the first later line that closes a brace back to the opener's own depth.
fn close_of(before: &[i64], code: &[String], at: usize) -> usize {
    let start = before.get(at).copied().unwrap_or(0);
    let mut line = at + 1;
    while let Some(text) = code.get(line) {
        if before[line] == start + 1 && text.contains('}') {
            return line;
        }
        line += 1;
    }
    at
}

// Run exactly these tests in one unit, one file at a time: a file that declares no test is not handed to the runtime at all.
fn run(root: &Path, files: &[PathBuf], names: &[String], stop: &Arc<Stop>) -> Verdict {
    let loader = Loader::new();
    if names.is_empty() {
        return Verdict::Unchecked("no test was named".to_string());
    }
    let Some(node) = node() else {
        return Verdict::Unchecked(
            "node was found neither beside this executable nor on PATH".to_string(),
        );
    };
    let plausible: Vec<PathBuf> = files
        .iter()
        .filter(|file| declares(file, &loader))
        .cloned()
        .collect();
    if plausible.is_empty() {
        return Verdict::Unchecked("no test file was written".to_string());
    }
    let mut cmd = Command::new(node);
    // A type the runtime only strips would throw at run time: an enum, a namespace and a parameter property are all syntax the transformer must see.
    cmd.arg("--experimental-transform-types")
        .arg("--test")
        .arg("--test-reporter=tap")
        .arg(format!("--test-name-pattern={}", pattern(names)));
    for file in &plausible {
        cmd.arg(file);
    }
    cmd.current_dir(root);
    let Ok(ran) = gate::run(cmd, None, stop) else {
        return Verdict::Unchecked("node did not run".to_string());
    };
    if ran.stopped {
        return Verdict::Unchecked("the turn was stopped".to_string());
    }
    let verdict = outcome(root, &plausible, &ran.out);
    if matches!(verdict, Verdict::Unchecked(_)) && ran.code != Some(0) {
        return Verdict::Unchecked(said(&ran));
    }
    verdict
}

// Whether one file declares a test at all.
fn declares(file: &Path, loader: &Loader) -> bool {
    loader
        .read(file)
        .map(|text| {
            super::outline::read(&text)
                .code
                .iter()
                .any(|line| head(line))
        })
        .unwrap_or(false)
}

// The pattern the runtime filters by: every name, whole.
fn pattern(names: &[String]) -> String {
    let held: Vec<String> = names
        .iter()
        .map(|name| {
            let mut out = String::with_capacity(name.len() + 4);
            for ch in name.chars() {
                if !(ch.is_alphanumeric() || ch == ' ' || ch == '_' || ch == '-') {
                    out.push('\\');
                }
                out.push(ch);
            }
            format!("(?:{out})")
        })
        .collect();
    held.join("|")
}

// What one run said: how many passed, and one fault per test that failed, at the line the runtime named.
fn outcome(root: &Path, files: &[PathBuf], out: &str) -> Verdict {
    let mut passed = 0usize;
    let mut faults: Vec<Fault> = Vec::new();
    let mut hint: Option<String> = None;
    let mut pending: Option<Pending> = None;
    let mut block: Option<Block> = None;
    for raw in out.lines() {
        let text = raw.trim();
        let indent = raw.len() - raw.trim_start().len();
        if let Some(held) = block.as_mut() {
            if text.is_empty() || indent > held.indent {
                if !text.is_empty()
                    && let Some(one) = pending.as_mut()
                {
                    match held.field {
                        "error" => one.words.push(text.to_string()),
                        "stack" => one.stacked(text),
                        _ => {}
                    }
                }
                continue;
            }
            block = None;
        }
        // A subtest's name is announced above the verdict the runtime prints for it.
        if let Some(rest) = text.strip_prefix("# Subtest: ") {
            flush(root, files, &mut pending, &mut faults);
            hint = Some(rest.to_string());
            continue;
        }
        if text == "..." {
            flush(root, files, &mut pending, &mut faults);
            continue;
        }
        if text.starts_with("ok ") || text.starts_with("not ok ") {
            let failed = text.starts_with("not ok ");
            let named = text
                .split_once(" - ")
                .map(|(_, name)| name.trim().to_string())
                .or_else(|| hint.take())
                .unwrap_or_default();
            flush(root, files, &mut pending, &mut faults);
            hint = None;
            if failed {
                pending = Some(Pending::new(&named));
            } else {
                passed += 1;
            }
            continue;
        }
        let Some(held) = pending.as_mut() else {
            continue;
        };
        let Some((field, value)) = key(text) else {
            continue;
        };
        match field {
            "location" => {
                if let Some((path, at)) = place(value) {
                    held.file = path;
                    held.line = at;
                }
            }
            "type" => held.suite = value.contains("suite"),
            "error" => {
                if is_block(value) {
                    block = Some(Block { field, indent });
                } else {
                    held.words.push(value.to_string());
                }
            }
            "stack" if is_block(value) => block = Some(Block { field, indent }),
            _ => {}
        }
    }
    flush(root, files, &mut pending, &mut faults);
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

// One run of report lines under a key, still being read.
struct Block {
    field: &'static str,
    indent: usize,
}

// One test still waiting for the block under it to say where it failed.
struct Pending {
    name: String,
    file: String,
    line: usize,
    words: Vec<String>,
    suite: bool, // a group's own verdict, which reports the failures of the tests inside it
}

impl Pending {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            file: String::new(),
            line: 1,
            words: Vec::new(),
            suite: false,
        }
    }

    // The frame naming this test's own file stands where the assertion failed; the first frame answers only when no file was named at all.
    fn stacked(&mut self, text: &str) {
        let Some((path, line)) = frame(text) else {
            return;
        };
        if self.file.is_empty() || path == self.file {
            self.line = line;
        }
    }
}

// One failed test, once its block has said everything it had to say.
fn flush(root: &Path, files: &[PathBuf], pending: &mut Option<Pending>, faults: &mut Vec<Fault>) {
    let Some(held) = pending.take() else {
        return;
    };
    // A group reports the failures of the tests inside it, and each of those stands on its own already.
    if held.suite {
        return;
    }
    let file = if held.file.is_empty() {
        view::rel(root, files.first().map_or(Path::new(""), PathBuf::as_path))
    } else {
        view::rel(root, Path::new(&held.file))
    };
    let said = if held.words.is_empty() {
        "failed".to_string()
    } else {
        held.words.join(" ")
    };
    faults.push(Fault {
        file,
        line: held.line,
        message: format!("{}: {said}", held.name),
        helps: Vec::new(),
    });
}

// Whether a report value opens a block of lines below it: `|-`, `|`, `>-`.
fn is_block(value: &str) -> bool {
    matches!(value, "|-" | "|" | ">-" | ">")
}

// The key and value one report line carries: `location: '…'`, `error: |-`, `code: 'ERR_ASSERTION'`.
fn key(text: &str) -> Option<(&'static str, &str)> {
    let (field, value) = text.split_once(':')?;
    let field = match field {
        "location" => "location",
        "type" => "type",
        "error" => "error",
        "stack" => "stack",
        _ => return None,
    };
    Some((field, value.trim()))
}

// The file and line one `location: '/a/b.ts:12:3'` names.
// The file and the line one `location: '/a/b.ts:12:3'` names: its column is the last number, its line the one before it.
fn place(rest: &str) -> Option<(String, usize)> {
    let text = rest.trim().trim_matches('\'').trim_matches('"');
    let (head, _) = text.rsplit_once(':')?;
    let (path, line) = head.rsplit_once(':')?;
    Some((path.to_string(), line.parse().ok()?))
}

// The file and the line one stack frame names: `TestContext.<anonymous> (C:/a/b.ts:17:12)`.
fn frame(text: &str) -> Option<(String, usize)> {
    let inside = text
        .rsplit_once('(')
        .map_or(text, |(_, rest)| rest.trim_end_matches(')'));
    let (head, _) = inside.rsplit_once(':')?;
    let (path, line) = head.rsplit_once(':')?;
    Some((path.to_string(), line.parse().ok()?))
}

// What a node that reported nothing said about itself.
fn said(ran: &gate::Ran) -> String {
    ran.err
        .lines()
        .chain(ran.out.lines())
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string())
        .unwrap_or_else(|| "node exited without a report".to_string())
}
