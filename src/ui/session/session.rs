// One session: one connection and the session id stamped onto outbound frames.

use std::sync::{Mutex, MutexGuard};

use anyhow::Result;
use serde_json::json;

use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;

use super::up::Up;

pub struct Session {
    // The conversation this connection follows; `None` until a row exists.
    attached: Mutex<Option<i64>>,
    up: Up,
}

impl Session {
    pub fn open(endpoint: Endpoint, id: Option<i64>) -> Result<Session> {
        Ok(Session {
            attached: Mutex::new(id),
            up: Up::connect(endpoint)?,
        })
    }

    // Follow one conversation.
    pub fn attach(&self, id: i64) {
        *self.lock_attached() = Some(id);
    }

    pub fn detach(&self) {
        *self.lock_attached() = None;
    }

    // The slot is filled when the writer left it out: a zone reading another conversation keeps its own.
    // Returns whether the write reached the wire; the read half reports a dead connection.
    pub fn send(&self, mut frame: Frame) -> bool {
        let attached = *self.lock_attached();
        if let (Some(id), Some(object)) = (attached, frame.payload.as_object_mut())
            && !object.contains_key("session")
        {
            object.insert("session".to_string(), json!(id));
        }
        self.up.send(frame)
    }

    // The next frame the server says, waiting for it as long as the connection lives; `None` once it is gone.
    pub fn next(&self) -> Option<Frame> {
        self.up.next()
    }

    pub fn close(&self) {
        self.up.send(Frame::new("register", "bye", json!({})));
    }

    // Close the socket too: a reader asleep in `next` wakes at once.
    pub fn hang_up(&self) {
        self.up.close();
    }

    fn lock_attached(&self) -> MutexGuard<'_, Option<i64>> {
        self.attached.lock().unwrap_or_else(|e| e.into_inner())
    }
}
