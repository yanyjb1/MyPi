// Serialized MyPi IPC client wrapper separating RPC replies from asynchronous stream pushes.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};

use crate::ipc::client::Client;
use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;

pub type StreamHandler = Arc<dyn Fn(Frame) + Send + Sync>;
pub type CloseHandler = Arc<dyn Fn() + Send + Sync>;

pub struct IpcConn {
    client: Arc<Client>,
    rpc_lock: Mutex<()>,
    pending: Arc<Mutex<Option<Sender<Frame>>>>,
}

impl IpcConn {
    pub fn connect(
        endpoint: &Endpoint,
        on_stream: StreamHandler,
        on_close: CloseHandler,
    ) -> Result<Arc<Self>> {
        let viewer = Value::String(format!("acp-server-{}", std::process::id()));
        let client = Arc::new(Client::connect(endpoint, &viewer)?);
        let pending: Arc<Mutex<Option<Sender<Frame>>>> = Arc::new(Mutex::new(None));

        let reader_client = Arc::clone(&client);
        let reader_pending = Arc::clone(&pending);
        std::thread::Builder::new()
            .name("acp-srv-ipc".to_string())
            .spawn(move || {
                while let Some(frame) = reader_client.next() {
                    if frame.kind == "local" {
                        continue;
                    }
                    if frame.kind == "stream" {
                        on_stream(frame);
                        continue;
                    }
                    if let Some(tx) = reader_pending
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .take()
                    {
                        let _ = tx.send(frame);
                    }
                }
                let _ = reader_pending
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take();
                on_close();
            })
            .context("cannot start ACP server IPC reader")?;

        Ok(Arc::new(Self {
            client,
            rpc_lock: Mutex::new(()),
            pending,
        }))
    }

    pub fn call(&self, name: &str, payload: Value) -> Result<Value> {
        self.rpc("call", name, payload)
    }

    pub fn post(&self, name: &str, payload: Value) -> Result<Value> {
        self.rpc("post", name, payload)
    }

    pub fn subscribe(&self, name: &str, payload: Value) -> Result<Value> {
        self.rpc("subscribe", name, payload)
    }

    // `subscribe/watch` sends no reply frame; serialize with `rpc_lock` so ordering stays exact.
    pub fn watch(&self, session: Option<i64>) -> Result<()> {
        let _guard = self.rpc_lock.lock().unwrap_or_else(|e| e.into_inner());
        let payload = match session {
            Some(id) => json!({ "session": id }),
            None => json!({}),
        };
        self.client.send(Frame::new("subscribe", "watch", payload))
    }

    pub fn close(&self) {
        let _ = self.client.send(Frame::new("register", "bye", json!({})));
        self.client.close();
    }

    fn rpc(&self, kind: &str, name: &str, payload: Value) -> Result<Value> {
        let _guard = self.rpc_lock.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = mpsc::channel();
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        if let Err(err) = self.client.send(Frame::new(kind, name, payload)) {
            *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Err(err);
        }
        let reply = rx
            .recv()
            .map_err(|_| anyhow!("MyPi server disconnected during `{kind}/{name}`"))?;
        if let Some(err) = reply.payload.get("error") {
            return Err(anyhow!("{}", format_ipc_error(err)));
        }
        Ok(reply.payload)
    }
}

fn format_ipc_error(err: &Value) -> String {
    if let Some(s) = err.as_str() {
        return s.to_string();
    }
    if let Some(text) = err.get("text").and_then(Value::as_str) {
        return text.to_string();
    }
    if let Some(key) = err.get("key").and_then(Value::as_str) {
        if let Some(args) = err.get("args")
            && !args.is_null()
        {
            return format!("{key}: {args}");
        }
        return key.to_string();
    }
    err.to_string()
}
