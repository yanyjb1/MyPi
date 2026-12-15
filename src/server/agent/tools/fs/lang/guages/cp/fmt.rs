// CP syntax gate (`clang -fsyntax-only`) and commit-time formatter (`clang-format`).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::Loader;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

const STANDARD: &str = "-std=c++20";
const STYLE: &str = ".clang-format";

static MEMO: ParseMemo<(&'static str, PathBuf, u64)> = ParseMemo::new();

// Dry-run syntax gate: judges whether one C/C++ text parses at its path without rewriting it.
pub(crate) fn parse(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let half = language(path);
    MEMO.get_or((half, path.to_path_buf(), hash_text(text)), || {
        judge(text, path, half, stop)
    })
}

// Commit-time formatter: sets a text with `clang-format` only when the project provides `.clang-format`.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let style = style_of(path, &Loader::new())?;
    let named = style.parent()?.join(path.file_name()?);
    let mut cmd = Command::new(gate::program("clang-format")?);
    cmd.arg("--style=file")
        .arg(format!("--assume-filename={}", named.display()))
        .arg("-");
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn style_of(path: &Path, loader: &Loader) -> Option<PathBuf> {
    path.parent()?
        .ancestors()
        .map(|at| at.join(STYLE))
        .find(|file| loader.is_file(file))
}

fn language(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "c" => "c",
        _ => "c++",
    }
}

fn judge(text: &str, path: &Path, half: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("clang") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.args(["-fsyntax-only", "-x", half, "-ferror-limit=1"]);
    if half == "c++" {
        cmd.arg(STANDARD);
    }
    let mut dirs = super::graph::include_dirs(path, &Loader::new());
    if let Some(dir) = path.parent() {
        dirs.push(dir.to_path_buf());
    }
    for dir in dirs {
        cmd.arg("-I").arg(dir);
    }
    cmd.arg("-");

    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) if ran.code == Some(0) => Outcome::Parsed,
        Ok(ran) => match first(&ran.err) {
            Some((_, _, message)) if environmental(&message) => Outcome::Parsed,
            Some((line, column, message)) => Outcome::Unparsed(Unparsed {
                line,
                column,
                message,
            }),
            None => Outcome::Parsed,
        },
        Err(_) => Outcome::Parsed,
    }
}

fn environmental(message: &str) -> bool {
    message.contains("file not found")
        || message.contains("unsupported option")
        || message.contains("unknown argument")
}

fn first(err: &str) -> Option<(Option<usize>, Option<usize>, String)> {
    for raw in err.lines() {
        let raw = raw.strip_prefix("<stdin>:").unwrap_or(raw);
        let Some((place, rest)) = raw.split_once(':') else {
            continue;
        };
        let Ok(line) = place.parse::<usize>() else {
            continue;
        };
        let (head, tail) = rest.split_once(':').unwrap_or((rest, ""));
        let column = head.trim().parse::<usize>().ok();
        let rest = if tail.is_empty() { rest } else { tail };
        let said = rest.trim_start();
        let message = said
            .strip_prefix("fatal error: ")
            .or_else(|| said.strip_prefix("error: "));
        if let Some(message) = message {
            return Some((Some(line), column, message.trim().to_string()));
        }
    }
    None
}
