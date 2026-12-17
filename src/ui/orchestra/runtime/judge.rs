// External long-lived judge subprocess exchanging one JSON line per tick over stdin/stdout.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::super::spec::CircleAction;
use super::super::world::{Line, Reply};

// Payload written to the judge's stdin at the end of each tick.
#[derive(Debug, Serialize)]
pub(crate) struct JudgeInput {
    pub tick: usize,
    pub replies: Vec<JudgeReply>,
    pub circles: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct JudgeReply {
    pub from: String,
    pub raw: String,
    pub thoughts: Vec<String>,
    pub speeches: Vec<JudgeSpeech>,
}

#[derive(Debug, Serialize)]
pub(crate) struct JudgeSpeech {
    pub targets: Vec<String>,
    pub body: String,
}

// Command read from the judge's stdout after each tick.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct JudgeCommand {
    #[serde(default)]
    pub wake: Option<Vec<String>>,
    #[serde(default)]
    pub say: Vec<JudgeSay>,
    #[serde(default)]
    pub join: Vec<CircleAction>,
    #[serde(default)]
    pub leave: Vec<CircleAction>,
    #[serde(default)]
    pub stop: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct JudgeSay {
    pub to: String,
    pub text: String,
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

    // Send one tick's settled replies and read back the judge's JSON command line.
    pub(crate) fn step(&mut self, input: &JudgeInput) -> Result<JudgeCommand> {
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
        // Close stdin first so a cooperative judge exits its read loop cleanly.
        self.stdin.take();
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

// Build structured reply summaries for the judge from the once-parsed replies.
pub(crate) fn summarize_replies(replies: &[Reply]) -> Vec<JudgeReply> {
    replies
        .iter()
        .map(|reply| {
            let mut thoughts = Vec::new();
            let mut speeches = Vec::new();
            for line in &reply.lines {
                match line {
                    Line::Thought { raw } => thoughts.push(raw.clone()),
                    Line::Speech { targets, body, .. } => {
                        speeches.push(JudgeSpeech {
                            targets: targets.clone(),
                            body: body.clone(),
                        });
                    }
                }
            }
            JudgeReply {
                from: reply.from.clone(),
                raw: reply.raw.clone(),
                thoughts,
                speeches,
            }
        })
        .collect()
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
