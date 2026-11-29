// The shell layout: shfmt sets a text in the shell's own style, and that answer is what a commit writes back.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;

// How long one layout round trip may take before its tree is killed.
const LIMIT: Duration = Duration::from_secs(10);

// The dialect shfmt is told to read; `None` for zsh, whose grammar it does not set.
fn dialect(path: &Path) -> Option<&'static str> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("zsh") => None,
        Some("sh") => Some("posix"),
        _ => Some("bash"),
    }
}

// The text as shfmt sets it. `None` = no shfmt, a stopped turn, or a text shfmt refused; a commit then leaves the file as it is.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let dialect = dialect(path)?;
    let mut cmd = Command::new(program("shfmt")?);
    // `-` is the text on stdin, so nothing is read off the disk and the file keeps its own name.
    cmd.args(["--language-dialect", dialect, "-"]);
    let ran = gate::run(cmd, Some(text.as_bytes()), Some(LIMIT), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}