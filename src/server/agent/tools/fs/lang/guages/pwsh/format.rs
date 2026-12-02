// The PowerShell formatter: PSScriptAnalyzer's Invoke-Formatter sets a text in PowerShell's own style, and that answer is what a commit writes back.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::check::program;
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;

// The script that sets whatever arrives on stdin and writes it straight back out; a text is folded to Unix line ends first, since Invoke-Formatter refuses a text that mixes them, and its answer is folded back the same way.
const FORMAT: &str = "Import-Module PSScriptAnalyzer -ErrorAction Stop\n\
$t = [Console]::In.ReadToEnd()\n\
$t = $t -replace \"`r\", \"\"\n\
$r = Invoke-Formatter -ScriptDefinition $t\n\
[Console]::Out.Write(($r -replace \"`r\", \"\"))";

// The text as Invoke-Formatter sets it. `None` = no pwsh, no PSScriptAnalyzer, a stopped turn, or a text the formatter refused; a commit then leaves the file as it is.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(program("pwsh")?);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", FORMAT]);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}
