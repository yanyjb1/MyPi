// The SQL formatter: sqruff fix sets the text, and that answer is what a commit writes back.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::check::program;
use super::parse;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;

// The text as sqruff sets it. `None` = no sqruff, a stopped turn, or a text sqruff refused; a commit then leaves the file as it is.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(program("sqruff")?);
    cmd.arg("fix")
        .arg("-")
        .arg("--stdin-filename")
        .arg(path)
        .args(["-f", "none"]);
    if let Some(dialect) = parse::dialect(text, path) {
        cmd.arg("--dialect").arg(dialect);
    }
    if let Some(dir) = parse::config(path) {
        cmd.current_dir(&dir);
    }
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}
