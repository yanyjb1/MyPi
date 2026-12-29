// Standard ACP v1 client-side capabilities: filesystem (`fs/*`) and terminal (`terminal/*`).

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};

use crate::acp::schema::v1::{
    CreateTerminalParams, ReadTextFileParams, TerminalIdParams, WriteTextFileParams,
};

const DEFAULT_OUTPUT_LIMIT: usize = 512 * 1024;

struct TerminalState {
    output: Vec<u8>,
    truncated: bool,
    limit: usize,
    exited: bool,
    exit_code: Option<i32>,
}

struct ManagedTerminal {
    child: Mutex<Option<Child>>,
    state: Mutex<TerminalState>,
    done_cv: Condvar,
}

pub struct Host {
    next_term: AtomicU64,
    terminals: Mutex<HashMap<String, Arc<ManagedTerminal>>>,
}

impl Host {
    pub fn new() -> Self {
        Self {
            next_term: AtomicU64::new(1),
            terminals: Mutex::new(HashMap::new()),
        }
    }

    pub fn read_text_file(&self, params: ReadTextFileParams) -> Result<Value> {
        let raw = std::fs::read_to_string(&params.path)
            .with_context(|| format!("cannot read `{}`", params.path))?;
        let content = if params.line.is_some() || params.limit.is_some() {
            let start = params.line.unwrap_or(1).saturating_sub(1) as usize;
            let lines: Vec<&str> = raw.lines().collect();
            let slice = if start >= lines.len() {
                &[][..]
            } else if let Some(limit) = params.limit {
                let end = start.saturating_add(limit as usize).min(lines.len());
                &lines[start..end]
            } else {
                &lines[start..]
            };
            slice.join("\n")
        } else {
            raw
        };
        Ok(json!({ "content": content }))
    }

    pub fn write_text_file(&self, params: WriteTextFileParams) -> Result<Value> {
        let path = Path::new(&params.path);
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, params.content)
            .with_context(|| format!("cannot write `{}`", params.path))?;
        Ok(json!({}))
    }

    pub fn terminal_create(&self, params: CreateTerminalParams) -> Result<Value> {
        let mut cmd = Command::new(&params.command);
        cmd.args(&params.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(cwd) = &params.cwd
            && !cwd.is_empty()
        {
            cmd.current_dir(cwd);
        }
        for env in &params.env {
            cmd.env(&env.name, &env.value);
        }

        let mut child = cmd
            .spawn()
            .with_context(|| format!("cannot spawn terminal command `{}`", params.command))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let id = format!("term-{}", self.next_term.fetch_add(1, Ordering::Relaxed));
        let limit = params
            .output_byte_limit
            .unwrap_or(DEFAULT_OUTPUT_LIMIT)
            .max(1024);
        let term = Arc::new(ManagedTerminal {
            child: Mutex::new(Some(child)),
            state: Mutex::new(TerminalState {
                output: Vec::new(),
                truncated: false,
                limit,
                exited: false,
                exit_code: None,
            }),
            done_cv: Condvar::new(),
        });

        self.terminals
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), Arc::clone(&term));

        if let Some(out) = stdout {
            spawn_pipe_reader(out, Arc::clone(&term));
        }
        if let Some(err) = stderr {
            spawn_pipe_reader(err, Arc::clone(&term));
        }

        let watcher = Arc::clone(&term);
        let _ = std::thread::Builder::new()
            .name(format!("acp-{id}-wait"))
            .spawn(move || {
                loop {
                    let exited = {
                        let mut guard = watcher.child.lock().unwrap_or_else(|e| e.into_inner());
                        match guard.as_mut() {
                            Some(ch) => match ch.try_wait() {
                                Ok(Some(status)) => {
                                    *guard = None;
                                    Some(status.code())
                                }
                                Ok(None) => None,
                                Err(_) => {
                                    *guard = None;
                                    Some(None)
                                }
                            },
                            None => Some(None),
                        }
                    };
                    if let Some(code) = exited {
                        let mut st = watcher.state.lock().unwrap_or_else(|e| e.into_inner());
                        st.exited = true;
                        st.exit_code = code;
                        watcher.done_cv.notify_all();
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            });

        Ok(json!({ "terminalId": id }))
    }

    pub fn terminal_output(&self, params: TerminalIdParams) -> Result<Value> {
        let term = self.get_terminal(&params.terminal_id)?;
        let st = term.state.lock().unwrap_or_else(|e| e.into_inner());
        let text = String::from_utf8_lossy(&st.output).into_owned();
        let mut res = json!({
            "output": text,
            "truncated": st.truncated,
        });
        if st.exited {
            res["exitStatus"] = json!({
                "exitCode": st.exit_code,
                "signal": Value::Null,
            });
        }
        Ok(res)
    }

    pub fn terminal_wait_for_exit(&self, params: TerminalIdParams) -> Result<Value> {
        let term = self.get_terminal(&params.terminal_id)?;
        let mut st = term.state.lock().unwrap_or_else(|e| e.into_inner());
        while !st.exited {
            st = term.done_cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        Ok(json!({
            "exitCode": st.exit_code,
            "signal": Value::Null,
        }))
    }

    pub fn terminal_kill(&self, params: TerminalIdParams) -> Result<Value> {
        let term = self.get_terminal(&params.terminal_id)?;
        if let Some(ch) = term
            .child
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            let _ = ch.kill();
        }
        Ok(json!({}))
    }

    pub fn terminal_release(&self, params: TerminalIdParams) -> Result<Value> {
        let removed = self
            .terminals
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&params.terminal_id);
        if let Some(term) = removed
            && let Some(mut ch) = term.child.lock().unwrap_or_else(|e| e.into_inner()).take()
        {
            let _ = ch.kill();
            let _ = ch.wait();
        }
        Ok(json!({}))
    }

    pub fn shutdown(&self) {
        let all: Vec<Arc<ManagedTerminal>> = self
            .terminals
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
            .map(|(_, v)| v)
            .collect();
        for term in all {
            if let Some(mut ch) = term.child.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }

    fn get_terminal(&self, id: &str) -> Result<Arc<ManagedTerminal>> {
        self.terminals
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()
            .ok_or_else(|| anyhow!("unknown terminal `{id}`"))
    }
}

impl Default for Host {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn spawn_pipe_reader<R: Read + Send + 'static>(mut reader: R, term: Arc<ManagedTerminal>) {
    let _ = std::thread::Builder::new()
        .name("acp-term-read".to_string())
        .spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = reader.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                let mut st = term.state.lock().unwrap_or_else(|e| e.into_inner());
                st.output.extend_from_slice(&chunk[..n]);
                if st.output.len() > st.limit {
                    let excess = st.output.len() - st.limit;
                    st.output.drain(..excess);
                    st.truncated = true;
                }
            }
        });
}
