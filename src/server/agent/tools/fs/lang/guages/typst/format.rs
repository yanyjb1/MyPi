// The Typst formatter: typstyle sets the text read from stdin, and that answer is what a commit writes back.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;

// The text as typstyle sets it. `None` = no typstyle, a stopped turn, or a text typstyle refused; a commit then leaves the file as it is.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let cmd = Command::new(program("typstyle")?);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}
