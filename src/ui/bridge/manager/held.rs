// One held conversation: the session behind it, the question in flight, its listeners, and whether it is booked.

use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;
use crate::platform::mem;
use crate::ui::session::Session;

// How long a question waits for its answer before the connection is called dead.
const WAIT: Duration = Duration::from_secs(30);

// One held conversation: the session behind it, the question in flight, and its listeners.
pub struct Held {
    session: Option<i64>,
    conn: Session,
    state: Mutex<State>,
    // One question at a time: a reply names only kind and name, so a second would take the first's answer.
    job: Mutex<()>,
    touched: Mutex<Instant>,
    dead: Mutex<bool>,
}

struct State {
    // The question waiting for an answer that carries this kind and name.
    pending: Option<(String, String, Sender<Frame>)>,
    // Every event connection reading this session, under the id it joined with.
    listeners: Vec<(u64, Sender<Frame>)>,
    next: u64,
    // A round is running on this conversation, as its own frames have said.
    busy: bool,
    // A reader has listened on this connection before, so the watch `open` sent is the one that has run and a later listener needs its own.
    listened: bool,

    // Booked
    hosted: bool,
}

impl Held {
    pub(super) fn open(endpoint: &Endpoint, session: Option<i64>) -> Result<Held, String> {
        let conn = Session::open(endpoint.clone(), session).map_err(|e| e.to_string())?;
        let held = Held {
            session,
            conn,
            state: Mutex::new(State {
                pending: None,
                listeners: Vec::new(),
                next: 0,
                busy: false,
                listened: false,
                hosted: false,
            }),
            job: Mutex::new(()),
            touched: Mutex::new(Instant::now()),
            dead: Mutex::new(false),
        };
        if let Some(session) = session {
            // Watch is fire and forget: no answer comes, and this connection now hears the conversation.
            held.tell(Frame::new(
                "subscribe",
                "watch",
                json!({"session": session}),
            ));
        }
        Ok(held)
    }

    // One question and its answer, or nothing when the connection died or the answer never came.
    pub fn ask(&self, frame: Frame) -> Result<Frame, String> {
        let _job = self.job.lock().unwrap_or_else(|e| e.into_inner());
        if self.is_dead() {
            return Err("upstream_closed".to_string());
        }
        let (tx, rx) = mpsc::channel();
        {
            let mut state = self.state();
            state.pending = Some((frame.kind.clone(), frame.name.clone(), tx));
        }
        if !self.conn.send(frame) {
            self.state().pending = None;
            return Err("upstream_closed".to_string());
        }
        self.touch();
        match rx.recv_timeout(WAIT) {
            Ok(answer) => Ok(answer),
            Err(_) => {
                self.state().pending = None;
                Err("upstream_silent".to_string())
            }
        }
    }

    // A frame the server answers nothing to.
    pub fn tell(&self, frame: Frame) {
        self.conn.send(frame);
        self.touch();
    }

    // Nothing follows this connection any more: handing it back unbooks it, its jobs and tabs with it.
    pub fn close(&self) {
        if self.session.is_some() {
            let _ = self
                .conn
                .send(Frame::new("subscribe", "watch", json!({"session": null})));
        }
        self.conn.close();
        // The read half is asleep in `next`: closing the socket is what wakes it.
        self.conn.hang_up();
        *self.dead.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }

    // The id this listener joined under, so a peer that leaves takes only its own stream.
    // The first listener after a gap makes this connection follow again: the server answers with the round's frames it has not stored yet, which is what a page that lost its socket cannot read back.
    pub fn listen(&self, out: Sender<Frame>) -> Option<u64> {
        let (id, again, session) = {
            let mut state = self.state();
            state.next += 1;
            let id = state.next;
            let again = state.listeners.is_empty() && state.listened;
            state.listeners.push((id, out));
            state.listened = true;
            (id, again, self.session)
        };
        if again && let Some(session) = session {
            self.tell(Frame::new(
                "subscribe",
                "watch",
                json!({"session": session}),
            ));
        }
        self.touch();
        Some(id)
    }

    // A peer that left stops listening: its stream goes, so a quiet conversation can be let go.
    pub fn unlisten(&self, id: u64) {
        self.state().listeners.retain(|(held, _)| *held != id);
    }

    pub fn is_dead(&self) -> bool {
        *self.dead.lock().unwrap_or_else(|e| e.into_inner())
    }

    // Whether a round is running on this conversation, as its own frames have said.
    pub fn busy(&self) -> bool {
        self.state().busy
    }

    // Keep this connection open with nobody watching: the whole of what hosting is.
    pub fn book(&self) {
        self.state().hosted = true;
    }

    // Give it back: from here only a watcher or a running round keeps it.
    pub fn unbook(&self) {
        self.state().hosted = false;
    }

    // Whether an adapter handed this connection over and has not taken it back.
    pub fn is_hosted(&self) -> bool {
        self.state().hosted
    }

    pub(super) fn is_stale(&self, idle: Duration) -> bool {
        let state = self.state();
        if state.busy || !state.listeners.is_empty() {
            return false;
        }
        drop(state);
        self.last() >= idle
    }

    fn last(&self) -> Duration {
        self.touched
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .elapsed()
    }

    fn touch(&self) {
        *self.touched.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    // The next frame the session says, handed to the question waiting for it or to whoever listens.
    // Waiting blocks until the next frame or until the connection is gone.
    pub(super) fn read(&self) {
        loop {
            let Some(frame) = self.conn.next() else {
                *self.dead.lock().unwrap_or_else(|e| e.into_inner()) = true;
                let notice = Frame::new("local", "disconnected", json!({}));
                self.fanout(&notice);
                // The stream ends here too: every peer waiting on it is let go, not kept waiting forever.
                self.state().listeners.clear();
                return;
            };
            self.absorb(frame);
        }
    }

    fn absorb(&self, frame: Frame) {
        if frame.kind == "stream" || frame.kind == "local" {
            self.fanout(&frame);
            return;
        }
        let mut state = self.state();
        let mut asked = false;
        if let Some((kind, name, _)) = &state.pending {
            asked = *kind == frame.kind && *name == frame.name;
        }
        if asked && let Some((_, _, tx)) = state.pending.take() {
            let _ = tx.send(frame);
            return;
        }
        drop(state);
        self.fanout(&frame);
    }

    // One frame to every listener; the receipt that ends the turn leaves the session idle, and the memory the round held goes with it.
    fn fanout(&self, frame: &Frame) {
        let mut state = self.state();
        let closed = frame.kind == "stream" && closes(frame);
        if frame.kind == "stream" {
            state.busy = !closed;
        }
        let mut dead = Vec::new();
        for (at, (_, listener)) in state.listeners.iter().enumerate() {
            if listener.send(frame.clone()).is_err() {
                dead.push(at);
            }
        }
        for at in dead.into_iter().rev() {
            state.listeners.remove(at);
        }
        drop(state);
        self.touch();
        if closed {
            mem::reclaim();
        }
    }
}

// Whether a stream frame is the receipt that ends the turn: a frame carrying ranges and saying so.
fn closes(frame: &Frame) -> bool {
    if frame.name == "notice" || frame.name == "signal" || frame.payload.get("ranges").is_none() {
        return false;
    }
    frame
        .payload
        .get("closed")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true)
}
