// ACP stdio server entry: binds stdin/stdout JSON-RPC wire to MyPi's local IPC endpoint.

use std::sync::{Arc, Condvar, Mutex};

use anyhow::Result;
use serde_json::Value;

use crate::acp::wire::Wire;
use crate::ipc::endpoint::Endpoint;

use super::ipc::IpcConn;
use super::state::ServerState;

pub(super) struct ServerBridge {
    pub(super) wire: Arc<Wire>,
    pub(super) ipc: Arc<IpcConn>,
    pub(super) state: Arc<Mutex<ServerState>>,
}

struct BridgeSlot {
    cell: Mutex<Option<Arc<ServerBridge>>>,
    ready: Condvar,
}

impl BridgeSlot {
    fn new() -> Self {
        Self {
            cell: Mutex::new(None),
            ready: Condvar::new(),
        }
    }

    fn set(&self, bridge: Arc<ServerBridge>) {
        let mut guard = self.cell.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(bridge);
        self.ready.notify_all();
    }

    fn wait(&self) -> Arc<ServerBridge> {
        let mut guard = self.cell.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(b) = guard.as_ref() {
                return Arc::clone(b);
            }
            guard = self.ready.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }
}

// Run the standard ACP v1 stdio server until stdin closes.
pub fn run(endpoint: Endpoint) -> Result<()> {
    let state = Arc::new(Mutex::new(ServerState::default()));
    let slot = Arc::new(BridgeSlot::new());

    let stream_slot = Arc::clone(&slot);
    let close_state = Arc::clone(&state);
    let ipc = IpcConn::connect(
        &endpoint,
        Arc::new(move |frame| {
            stream_slot.wait().on_stream(frame);
        }),
        Arc::new(move || {
            close_state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .finish_all_disconnected();
        }),
    )?;

    let req_slot = Arc::clone(&slot);
    let notif_slot = Arc::clone(&slot);
    let (wire, reader) = Wire::stdio(
        Arc::new(move |id: Value, method: String, params: Value| {
            let b = req_slot.wait();
            match b.handle_request(&method, params) {
                Ok(val) => {
                    let new_sid = (method == crate::acp::schema::v1::methods::SESSION_NEW)
                        .then(|| {
                            val.get("sessionId")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                        })
                        .flatten();
                    let _ = b.wire.respond_ok(id, val);
                    if let Some(sid) = new_sid {
                        b.emit_available_commands(&sid);
                    }
                }
                Err(err) => {
                    let _ = b.wire.respond_err(id, -32000, &format!("{err:#}"));
                }
            }
        }),
        Arc::new(move |method: String, params: Value| {
            notif_slot.wait().handle_notification(&method, params);
        }),
    )?;

    let bridge = Arc::new(ServerBridge { wire, ipc, state });
    slot.set(Arc::clone(&bridge));

    let _ = reader.join();
    bridge.ipc.close();
    Ok(())
}
