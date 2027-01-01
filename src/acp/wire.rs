// Bidirectional JSON-RPC 2.0 over newline-delimited stdio, shared by ACP client and server.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};

use crate::platform::proc::{Origin, Process};

pub type RequestHandler = Arc<dyn Fn(Value, String, Value) + Send + Sync>;
pub type NotificationHandler = Arc<dyn Fn(String, Value) + Send + Sync>;

pub struct Wire {
    out: Mutex<Box<dyn Write + Send>>,
    process: Mutex<Option<Process>>,
    next_id: AtomicI64,
    pending: Arc<Mutex<HashMap<i64, Sender<Result<Value>>>>>,
    stderr_tail: Arc<Mutex<Vec<String>>>,
}

impl Wire {
    // Spawn an external ACP agent subprocess and start background stdout/stderr readers.
    pub fn spawn(
        command: &str,
        cwd: &Path,
        on_request: RequestHandler,
        on_notification: NotificationHandler,
    ) -> Result<Arc<Self>> {
        let parts = split_command(command)?;
        let (prog, args) = parts
            .split_first()
            .ok_or_else(|| anyhow!("empty ACP command"))?;

        let mut cmd = Command::new(prog);
        cmd.args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let process = Process::spawn(Origin::Frontend, &mut cmd)
            .with_context(|| format!("cannot spawn ACP agent `{command}`"))?;
        let stdin = process.take_stdin().context("ACP child has no stdin")?;
        let stdout = process.take_stdout().context("ACP child has no stdout")?;
        let stderr = process.take_stderr().context("ACP child has no stderr")?;

        let pending: Arc<Mutex<HashMap<i64, Sender<Result<Value>>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let stderr_tail: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

        let wire = Arc::new(Self {
            out: Mutex::new(Box::new(stdin)),
            process: Mutex::new(Some(process)),
            next_id: AtomicI64::new(1),
            pending: Arc::clone(&pending),
            stderr_tail: Arc::clone(&stderr_tail),
        });

        std::thread::Builder::new()
            .name("acp-stderr".to_string())
            .spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    let mut buf = stderr_tail.lock().unwrap_or_else(|e| e.into_inner());
                    if buf.len() >= 100 {
                        buf.remove(0);
                    }
                    buf.push(line);
                }
            })
            .context("cannot start acp-stderr thread")?;

        let _ = spawn_reader(
            "acp-stdout",
            stdout,
            pending,
            on_request,
            on_notification,
            "ACP agent process exited",
        )?;

        Ok(wire)
    }

    // Serve ACP over this process's own stdin/stdout; join the returned handle to wait for EOF.
    pub fn stdio(
        on_request: RequestHandler,
        on_notification: NotificationHandler,
    ) -> Result<(Arc<Self>, JoinHandle<()>)> {
        let pending: Arc<Mutex<HashMap<i64, Sender<Result<Value>>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let wire = Arc::new(Self {
            out: Mutex::new(Box::new(io::stdout())),
            process: Mutex::new(None),
            next_id: AtomicI64::new(1),
            pending: Arc::clone(&pending),
            stderr_tail: Arc::new(Mutex::new(Vec::new())),
        });
        let reader = spawn_reader(
            "acp-stdin",
            io::stdin(),
            pending,
            on_request,
            on_notification,
            "ACP client closed stdio",
        )?;
        Ok((wire, reader))
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        if let Err(err) = self.write_json(&payload) {
            self.pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
            return Err(err);
        }
        rx.recv().map_err(|_| {
            let tail = self.stderr_summary();
            if tail.is_empty() {
                anyhow!("ACP peer closed before replying to `{method}`")
            } else {
                anyhow!("ACP peer closed before replying to `{method}`:\n{tail}")
            }
        })?
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.write_json(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        }))
    }

    pub fn respond_ok(&self, id: Value, result: Value) -> Result<()> {
        self.write_json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result,
        }))
    }

    pub fn respond_err(&self, id: Value, code: i64, message: &str) -> Result<()> {
        self.write_json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message },
        }))
    }

    pub fn stderr_summary(&self) -> String {
        let buf = self.stderr_tail.lock().unwrap_or_else(|e| e.into_inner());
        buf.iter()
            .rev()
            .take(10)
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.process.lock()
            && let Some(process) = guard.take()
        {
            process.stop();
            let _ = process.wait();
        }
    }

    fn write_json(&self, value: &Value) -> Result<()> {
        let mut line = serde_json::to_vec(value)?;
        line.push(b'\n');
        let mut out = self.out.lock().unwrap_or_else(|e| e.into_inner());
        out.write_all(&line)?;
        out.flush()?;
        Ok(())
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn spawn_reader<R: Read + Send + 'static>(
    name: &str,
    input: R,
    pending: Arc<Mutex<HashMap<i64, Sender<Result<Value>>>>>,
    on_request: RequestHandler,
    on_notification: NotificationHandler,
    eof_msg: &'static str,
) -> Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            let reader = BufReader::new(input);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                let has_method = msg.get("method").and_then(Value::as_str);
                let id = msg.get("id").cloned();

                match (has_method, id) {
                    (Some(method), Some(req_id)) => {
                        let method = method.to_string();
                        let params = msg.get("params").cloned().unwrap_or(Value::Null);
                        let handler = Arc::clone(&on_request);
                        let _ = std::thread::Builder::new()
                            .name("acp-in-req".to_string())
                            .spawn(move || handler(req_id, method, params));
                    }
                    (Some(method), None) => {
                        let params = msg.get("params").cloned().unwrap_or(Value::Null);
                        on_notification(method.to_string(), params);
                    }
                    (None, Some(resp_id)) => {
                        if let Some(num) = resp_id.as_i64()
                            && let Some(tx) = pending
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .remove(&num)
                        {
                            let outcome = if let Some(err) = msg.get("error") {
                                let code =
                                    err.get("code").and_then(Value::as_i64).unwrap_or(-32000);
                                let text = err
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("ACP error");
                                Err(anyhow!("ACP error ({code}): {text}"))
                            } else {
                                Ok(msg.get("result").cloned().unwrap_or(Value::Null))
                            };
                            let _ = tx.send(outcome);
                        }
                    }
                    (None, None) => {}
                }
            }
            let mut map = pending.lock().unwrap_or_else(|e| e.into_inner());
            for (_, tx) in map.drain() {
                let _ = tx.send(Err(anyhow!("{eof_msg}")));
            }
        })
        .with_context(|| format!("cannot start {name} thread"))
}

// Split a shell-style command string into argv tokens supporting single/double quotes.
pub fn split_command(input: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut has_token = false;

    for ch in input.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            has_token = true;
            continue;
        }
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                cur.push(ch);
            }
            continue;
        }
        if in_double {
            match ch {
                '"' => in_double = false,
                '\\' => escaped = true,
                _ => cur.push(ch),
            }
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                has_token = true;
            }
            '\'' => {
                in_single = true;
                has_token = true;
            }
            '"' => {
                in_double = true;
                has_token = true;
            }
            c if c.is_whitespace() => {
                if has_token {
                    out.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            _ => {
                cur.push(ch);
                has_token = true;
            }
        }
    }
    if in_single || in_double {
        bail!("unclosed quote in ACP command `{input}`");
    }
    if has_token {
        out.push(cur);
    }
    Ok(out)
}
