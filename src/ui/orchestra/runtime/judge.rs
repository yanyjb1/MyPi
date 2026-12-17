// External long-lived state-machine script exchanging one JSON line per tick over stdin/stdout.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// Payload written to the external script's stdin.
#[derive(Debug, Serialize)]
pub(crate) struct JudgeInput<'a> {
    pub tick: usize,
    pub roles: &'a [String],
    pub replies: &'a BTreeMap<String, String>,
    pub state: &'a Value,
}

// Command read from the external script's stdout.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct JudgeCommand {
    // Roles to wake on the next tick, mapped to the prompt text delivered to each role.
    #[serde(default)]
    pub wake: Option<BTreeMap<String, String>>,
    // Arbitrary structured events to append verbatim to `events.jsonl`.
    #[serde(default)]
    pub events: Vec<Value>,
    // Optional opaque state persisted in `checkpoint.json` and passed back on `--resume`.
    #[serde(default)]
    pub state: Option<Value>,
    #[serde(default)]
    pub stop: bool,
}

pub(crate) struct Judge {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Judge {
    pub(crate) fn spawn(cmd: &str, base_dir: &Path, branch_id: &str, seed: u64) -> Result<Self> {
        let mut command = shell_command(cmd);
        command
            .current_dir(base_dir)
            .env("MYPI_BRANCH_ID", branch_id)
            .env("MYPI_SEED", seed.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let mut child = command
            .spawn()
            .with_context(|| format!("failed to spawn judge command `{cmd}`"))?;
        let stdin = child.stdin.take().context("judge stdin unavailable")?;
        let stdout = child.stdout.take().context("judge stdout unavailable")?;
        Ok(Judge {
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
        })
    }

    // Send one tick's replies and read back the script's JSON command line.
    pub(crate) fn step(&mut self, input: &JudgeInput<'_>) -> Result<JudgeCommand> {
        let stdin = self.stdin.as_mut().context("judge stdin already closed")?;
        serde_json::to_writer(&mut *stdin, input)?;
        stdin.write_all(b"\n")?;
        stdin.flush()?;

        let mut line = String::new();
        let n = self
            .stdout
            .read_line(&mut line)
            .context("failed reading judge stdout")?;
        if n == 0 {
            bail!("judge process exited unexpectedly without returning a command");
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Ok(JudgeCommand::default());
        }
        serde_json::from_str(trimmed)
            .with_context(|| format!("invalid JSON command from judge: `{trimmed}`"))
    }
}

impl Drop for Judge {
    fn drop(&mut self) {
        // Close stdin first and allow a brief grace window for clean shutdown.
        self.stdin.take();
        let deadline = Instant::now() + Duration::from_millis(200);
        while Instant::now() < deadline {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn shell_command(cmd: &str) -> Command {
    #[cfg(windows)]
    {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(cmd);
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("sh");
        c.arg("-c").arg(cmd);
        c
    }
}
