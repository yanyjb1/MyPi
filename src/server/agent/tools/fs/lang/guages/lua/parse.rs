// The Lua parser: stylua judges whether a text parses, and its refusal reaches the gate. Only a real parse break stops a write.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, Unparsed};

// Whether one text parses: stylua lays it out in memory, and a parse break it names on its error stream becomes the fault the gate reads. A text stylua sets is parsed; a missing binary is no verdict against the text.
pub(crate) fn gate(text: &str, path: &Path, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = program("stylua") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.arg("-")
        .arg("--search-parent-directories")
        .arg("--stdin-filepath")
        .arg(path);
    let ran = match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) => ran,
        Err(_) => return Outcome::Parsed,
    };
    if ran.stopped {
        return Outcome::Stopped;
    }
    if ran.code == Some(0) {
        return Outcome::Parsed;
    }
    match broken(&ran.err) {
        Some(fault) => Outcome::Unparsed(fault),
        None => Outcome::Parsed,
    }
}

// The parse break stylua names on its error stream, its own words kept and the `(line:col ...)` it points at read out.
fn broken(err: &str) -> Option<Unparsed> {
    let said = err.lines().find(|line| line.contains("error parsing"))?;
    let message = said.trim().to_string();
    let (line, column) = spot(&message);
    Some(Unparsed {
        line,
        column,
        message,
    })
}

// The `(line:col ...)` a stylua parse break carries, its two numbers read 1-based.
fn spot(said: &str) -> (Option<usize>, Option<usize>) {
    let Some(open) = said.find('(') else {
        return (None, None);
    };
    let head: String = said[open + 1..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ':')
        .collect();
    let mut parts = head.split(':');
    let line = parts.next().and_then(|n| n.parse().ok());
    let column = parts.next().and_then(|n| n.parse().ok());
    (line, column)
}
