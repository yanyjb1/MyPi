// External long-lived judge script exchanging one JSON line per call over stdin/stdout.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RoleInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vars: BTreeMap<String, String>,
}

// Event written to the judge's stdin.
#[derive(Debug, Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub(crate) enum EngineEvent<'a> {
    Start {
        round: usize,
        roles: &'a [RoleInfo],
        params: &'a BTreeMap<String, Value>,
    },
    Load {
        state: &'a Value,
    },
    Result {
        call: &'a str,
        round: usize,
        result: &'a Value,
    },
    End {
        reason: &'a str,
    },
}

// Raw function call read from the judge's stdout.
#[derive(Debug, Deserialize)]
pub(crate) struct RawJudgeCall {
    pub call: String,
    #[serde(default)]
    pub args: Value,
    #[serde(default)]
    pub state: Option<Value>,
}

// Structured judge failure so the conductor can pause and save a resumable checkpoint.
#[derive(Debug, Clone)]
pub(crate) enum JudgeError {
    SpawnFailed(String),
    WriteFailed(String),
    ReadFailed(String),
    Eof { exit_status: Option<String> },
    InvalidJson { raw: String, error: String },
    InvalidCall { call: String, detail: String },
}

impl fmt::Display for JudgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JudgeError::SpawnFailed(msg) => write!(f, "failed to spawn judge: {msg}"),
            JudgeError::WriteFailed(msg) => write!(f, "failed writing to judge stdin: {msg}"),
            JudgeError::ReadFailed(msg) => write!(f, "failed reading judge stdout: {msg}"),
            JudgeError::Eof {
                exit_status: Some(status),
            } => write!(f, "judge process exited unexpectedly ({status})"),
            JudgeError::Eof { exit_status: None } => {
                write!(f, "judge closed stdout unexpectedly (EOF)")
            }
            JudgeError::InvalidJson { raw, error } => {
                write!(f, "invalid JSON from judge ({error}): `{raw}`")
            }
            JudgeError::InvalidCall { call, detail } => {
                write!(f, "invalid judge call `{call}`: {detail}")
            }
        }
    }
}

pub(crate) struct Judge {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Judge {
    pub(crate) fn spawn(cmd: &str, base_dir: &Path) -> std::result::Result<Self, JudgeError> {
        let mut command = shell_command(cmd);
        command
            .current_dir(base_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let mut child = command
            .spawn()
            .map_err(|e| JudgeError::SpawnFailed(format!("`{cmd}`: {e}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| JudgeError::SpawnFailed("judge stdin unavailable".to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| JudgeError::SpawnFailed("judge stdout unavailable".to_string()))?;
        Ok(Judge {
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
        })
    }

    pub(crate) fn send_event(
        &mut self,
        event: &EngineEvent<'_>,
    ) -> std::result::Result<(), JudgeError> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| JudgeError::WriteFailed("judge stdin already closed".to_string()))?;
        serde_json::to_writer(&mut *stdin, event)
            .map_err(|e| JudgeError::WriteFailed(e.to_string()))?;
        stdin
            .write_all(b"\n")
            .map_err(|e| JudgeError::WriteFailed(e.to_string()))?;
        stdin
            .flush()
            .map_err(|e| JudgeError::WriteFailed(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn read_call(&mut self) -> std::result::Result<RawJudgeCall, JudgeError> {
        let mut line = String::new();
        let n = self
            .stdout
            .read_line(&mut line)
            .map_err(|e| JudgeError::ReadFailed(e.to_string()))?;
        if n == 0 {
            let exit_status = self.poll_exit_status(Duration::from_millis(50));
            return Err(JudgeError::Eof { exit_status });
        }
        let trimmed = line.trim();
        serde_json::from_str(trimmed).map_err(|e| JudgeError::InvalidJson {
            raw: trimmed.to_string(),
            error: e.to_string(),
        })
    }

    pub(crate) fn send_end_and_close(&mut self, reason: &str) {
        let _ = self.send_event(&EngineEvent::End { reason });
        self.stdin.take();
    }

    fn poll_exit_status(&mut self, wait: Duration) -> Option<String> {
        let deadline = Instant::now() + wait;
        loop {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Some(status.to_string());
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Judge {
    fn drop(&mut self) {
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
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        c.arg("/S").arg("/C").raw_arg(format!("\"{cmd}\""));
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("sh");
        c.arg("-c").arg(cmd);
        c
    }
}
