// The upstream half: one IPC connection, frames out and frames in.

use anyhow::Result;
use serde_json::Value;

use crate::ipc::client::Client;
use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;

pub struct Up {
    client: Client,
}

impl Up {
    pub fn connect(endpoint: Endpoint) -> Result<Up> {
        Ok(Up {
            client: Client::connect(&endpoint, &viewer())?,
        })
    }

    // A write that fails returns false; the read half reports the death.
    pub fn send(&self, frame: Frame) -> bool {
        self.client.send(frame).is_ok()
    }

    // The next frame, waiting for it as long as the connection lives; `None` once it is gone.
    pub fn next(&self) -> Option<Frame> {
        self.client.next()
    }

    // Close the socket: a reader asleep in `next` returns at once.
    pub fn close(&self) {
        self.client.close();
    }
}

// This connection's name on the wire, unique per process by a counter.
fn viewer() -> Value {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock is after the epoch")
        .as_nanos();
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    Value::String(format!("{}-{now}-{seq}", std::process::id()))
}
