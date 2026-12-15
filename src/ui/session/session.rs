// One session: one connection, the session id on the way out, and the structural window that goes with it.

use std::sync::{Mutex, MutexGuard};

use anyhow::Result;
use serde_json::{Value, json};

use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;

use super::structure::{Structure, ranges_of};
use super::up::Up;

pub struct Session {
    // The conversation this connection follows; `None` until a row exists.
    attached: Mutex<Option<i64>>,
    up: Up,
    // The structural window, folded from each frame; a zone may read it for the rounds and cuts.
    structure: Mutex<Structure>,
}

impl Session {
    pub fn open(endpoint: Endpoint, id: Option<i64>) -> Result<Session> {
        Ok(Session {
            attached: Mutex::new(id),
            up: Up::connect(endpoint)?,
            structure: Mutex::new(Structure::default()),
        })
    }

    // Follow one conversation; the window the last one showed goes with it.
    pub fn attach(&self, id: i64) {
        *self.lock_attached() = Some(id);
        self.lock_structure().clear();
    }

    pub fn detach(&self) {
        *self.lock_attached() = None;
        self.lock_structure().clear();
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
        let frame = self.up.next()?;
        self.absorb(&frame.payload);
        Some(frame)
    }

    pub fn structure(&self) -> Structure {
        self.lock_structure().clone()
    }

    pub fn close(&self) {
        self.up.send(Frame::new("register", "bye", json!({})));
    }

    // Close the socket too: a reader asleep in `next` wakes at once.
    pub fn hang_up(&self) {
        self.up.close();
    }

    // Only the attached conversation's structure reaches the window: a page may read another.
    fn absorb(&self, content: &Value) {
        if !self.mine(content) {
            return;
        }
        if let Some(signal) = content.get("signal").and_then(Value::as_str) {
            if signal == "rewind"
                && let Some(block) = content.get("block").and_then(Value::as_i64)
            {
                let forked = content
                    .get("session")
                    .and_then(Value::as_i64)
                    .is_some_and(|target| Some(target) != *self.lock_attached());
                if !forked {
                    self.lock_structure().update(None, &[[block, block]], false);
                }
            }
            return;
        }
        if let Some(snapshot) = content.get("structure").filter(|value| value.is_array()) {
            *self.lock_structure() = Structure::of(snapshot);
            return;
        }
        self.round(content);
    }

    // Whether a frame speaks about the conversation this connection follows.
    fn mine(&self, content: &Value) -> bool {
        match (
            content.get("session").and_then(Value::as_i64),
            *self.lock_attached(),
        ) {
            (Some(said), Some(attached)) => said == attached,
            (Some(_), None) => false,
            (None, _) => true,
        }
    }

    fn round(&self, value: &Value) {
        let Some(turn) = value.get("turn").and_then(Value::as_i64) else {
            return;
        };
        let Some(ranges) = value.get("ranges").and_then(ranges_of) else {
            return;
        };
        let compact = value
            .get("compact")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.lock_structure().update(Some(turn), &ranges, compact);
    }

    fn lock_attached(&self) -> MutexGuard<'_, Option<i64>> {
        self.attached.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn lock_structure(&self) -> MutexGuard<'_, Structure> {
        self.structure.lock().unwrap_or_else(|e| e.into_inner())
    }
}
