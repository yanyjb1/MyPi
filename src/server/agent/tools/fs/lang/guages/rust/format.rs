// The Rust formatter: rustfmt sets a text under the crate's own edition, and that answer is what a commit writes back.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;

// The text as rustfmt sets it. `None` = no rustfmt, a stopped turn, or a text rustfmt would not touch; a commit then leaves the file as it is.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let edition = super::parse::edition(path);
    let mut cmd = Command::new(gate::beside("rustfmt"));
    cmd.args(["--edition", &edition, "--emit", "stdout", "--quiet"]);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}
