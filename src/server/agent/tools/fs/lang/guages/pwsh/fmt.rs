// PowerShell syntax gate (`Parser::ParseInput`) and commit-time formatter (`Invoke-Formatter`).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

const PARSE: &str = "$t=$null; $e=$null\n\
[void][System.Management.Automation.Language.Parser]::ParseInput([Console]::In.ReadToEnd(), [ref]$t, [ref]$e)\n\
$o = @($e | Select-Object @{n='Line';e={$_.Extent.StartLineNumber}}, @{n='Column';e={$_.Extent.StartColumnNumber}}, @{n='Message';e={$_.Message}})\n\
ConvertTo-Json -InputObject $o -Depth 3 -Compress";

const FORMAT: &str = "Import-Module PSScriptAnalyzer -ErrorAction Stop\n\
$t = [Console]::In.ReadToEnd()\n\
$t = $t -replace \"`r\", \"\"\n\
$r = Invoke-Formatter -ScriptDefinition $t\n\
[Console]::Out.Write(($r -replace \"`r\", \"\"))";

static MEMO: ParseMemo = ParseMemo::new();

// Dry-run syntax gate: judges whether one PowerShell text parses without rewriting it.
pub(crate) fn parse(text: &str, _path: &Path, stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text, stop))
}

// Commit-time formatter: sets a PowerShell text with `Invoke-Formatter`, or `None` when unavailable or refused.
pub(crate) fn layout(text: &str, _path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(gate::program("pwsh")?);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", FORMAT]);
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    (ran.code == Some(0)).then_some(ran.out)
}

fn judge(text: &str, stop: &Arc<Stop>) -> Outcome {
    let Some(bin) = gate::program("pwsh") else {
        return Outcome::Parsed;
    };
    let mut cmd = Command::new(bin);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", PARSE]);
    match gate::run(cmd, Some(text.as_bytes()), stop) {
        Ok(ran) if ran.stopped => Outcome::Stopped,
        Ok(ran) => match reported(&ran.out) {
            Some(fault) => Outcome::Unparsed(fault),
            None => Outcome::Parsed,
        },
        Err(_) => Outcome::Parsed,
    }
}

fn reported(out: &str) -> Option<Unparsed> {
    let report = serde_json::from_str::<serde_json::Value>(out.trim()).ok()?;
    let first = report.as_array()?.first()?;
    let line = first
        .get("Line")
        .and_then(serde_json::Value::as_u64)
        .map(|n| n as usize);
    let column = first
        .get("Column")
        .and_then(serde_json::Value::as_u64)
        .map(|n| n as usize);
    let message = first
        .get("Message")
        .and_then(|m| m.as_str())
        .unwrap_or("PowerShell refused the text")
        .trim()
        .to_string();
    Some(Unparsed {
        line,
        column,
        message,
    })
}
