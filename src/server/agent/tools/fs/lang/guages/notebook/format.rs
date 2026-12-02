// The notebook formatter: ruff sets a text under the name it would have on disk, and that answer is what a commit writes back.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;

// The text as ruff sets it. `None` = no ruff, a stopped turn, or a text ruff refused; a commit then leaves the file as it is.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(program("ruff")?);
    cmd.args(["format", "--stdin-filename"]).arg(path).arg("-");
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}
