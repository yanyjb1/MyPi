// The session stream: the connection table, the turn each session is in, and the buffer a late watcher catches up from.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::ipc::contract::{Frame, Outgoing, Text};
use crate::platform::mem;
use crate::server::agent::contract::message::Usage;
use crate::server::agent::r#loop::{Element, Event, Stream, ToolEvent};
use crate::server::agent::tools::fs::lang;

// One write's result, ready to be said on the session stream.
pub(crate) struct Signal {
    pub session: i64,
    pub name: &'static str,
    pub content: Value,
}

// One connection's outbound end and what it currently follows.
struct Entry {
    viewer: Option<String>,
    session: Option<i64>,
    tx: Sender<Outgoing>,
}

// The turn a session is in, the name that opened it, and the viewer that did.
struct Active {
    ticket: u64,
    turn: i64,
    opened_by: &'static str,
    viewer: String,
}

// One reservation of a session's active slot, released unless `opened` consumes it.
pub(crate) struct Claim {
    session: i64,
    ticket: u64,
}

#[derive(Default)]
struct State {
    conns: HashMap<u64, Entry>,
    active: HashMap<i64, Active>,
    // Highest closed turn id observed per session, so a late `opened` or early `closed` never corrupts `active`.
    closed_turns: HashMap<i64, i64>,
    next_ticket: u64,
    // The viewer that put a message in the slot, waiting for the turn it opens.
    pending: HashMap<i64, String>,
    buffers: HashMap<i64, Vec<Arc<Frame>>>,
    // Per-session open fence watchers for streaming prose blocks, cleared on block boundaries.
    fences: HashMap<(i64, &'static str), lang::FenceWatch>,
    // The sessions a connection followed at the last change.
    watched: HashSet<i64>,
}

// Told, outside the state lock, that a session has no watcher left.
pub(crate) type Closer = Arc<dyn Fn(i64) + Send + Sync>;

// The stream: who follows which session, and what this turn has already said.
#[derive(Clone)]
pub(crate) struct Relay {
    state: Arc<Mutex<State>>,
    closer: Arc<Mutex<Option<Closer>>>,
}

impl Relay {
    // Hand back the one event sender the loop writes to: every frame a front end hears leaves by this queue, in the order the loop sent it.
    pub(crate) fn start() -> Result<(Relay, Sender<Event>)> {
        let relay = Relay {
            state: Arc::new(Mutex::new(State::default())),
            closer: Arc::new(Mutex::new(None)),
        };
        let (events, live) = mpsc::channel::<Event>();
        let me = relay.clone();
        std::thread::Builder::new()
            .name("api-live".to_string())
            .spawn(move || {
                for event in live {
                    me.event(event);
                }
            })
            .context("cannot start the live thread")?;
        Ok((relay, events))
    }

    pub(crate) fn attach(&self, conn: u64, tx: Sender<Outgoing>) {
        self.state().conns.insert(
            conn,
            Entry {
                viewer: None,
                session: None,
                tx,
            },
        );
    }

    pub(crate) fn hello(&self, conn: u64, viewer: String) {
        if let Some(entry) = self.state().conns.get_mut(&conn) {
            entry.viewer = Some(viewer);
        }
    }

    // Who to tell when a session's last watcher goes away.
    pub(crate) fn close_with(&self, closer: Closer) {
        *self.closer.lock().unwrap_or_else(|e| e.into_inner()) = Some(closer);
    }

    // Tell the closer about every session that just lost its last watcher.
    fn report(&self, gone: Vec<i64>) {
        if gone.is_empty() {
            return;
        }
        let closer = self
            .closer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(closer) = closer {
            let closer: &(dyn Fn(i64) + Send + Sync) = &*closer;
            for session in gone {
                closer(session);
            }
        }
    }

    pub(crate) fn detach(&self, conn: u64) {
        let gone = {
            let mut state = self.state();
            state.conns.remove(&conn);
            drop_unfollowed(&mut state)
        };
        self.report(gone);
    }

    pub(crate) fn viewer_of(&self, conn: u64) -> Option<String> {
        self.state()
            .conns
            .get(&conn)
            .and_then(|entry| entry.viewer.clone())
    }

    pub(crate) fn live(&self) -> usize {
        self.state().conns.len()
    }

    // This connection follows one session, or none, and hears whatever that turn already said.
    pub(crate) fn follow(&self, conn: u64, session: Option<i64>) {
        let gone = {
            let mut state = self.state();
            if let Some(entry) = state.conns.get_mut(&conn) {
                entry.session = session;
            }
            let replay = session
                .and_then(|session| state.buffers.get(&session).cloned())
                .unwrap_or_default();
            if let Some(tx) = state.conns.get(&conn).map(|entry| entry.tx.clone()) {
                for frame in replay {
                    let _ = tx.send(Outgoing::Frame(frame));
                }
            }
            drop_unfollowed(&mut state)
        };
        self.report(gone);
    }

    // Is a turn already running on this session?
    pub(crate) fn busy(&self, session: i64) -> bool {
        self.state().active.contains_key(&session)
    }

    // Is at least one front-end connection currently watching this session?
    pub(crate) fn has_watcher(&self, session: i64) -> bool {
        self.state()
            .conns
            .values()
            .any(|entry| entry.session == Some(session))
    }

    // Atomically reserve this session's active slot before launching its turn thread.
    pub(crate) fn claim(
        &self,
        conn: u64,
        session: i64,
        viewer: &str,
        opened_by: &'static str,
    ) -> Option<Claim> {
        let (claim, gone) = {
            let mut state = self.state();
            if state.active.contains_key(&session) {
                return None;
            }
            if let Some(entry) = state.conns.get_mut(&conn) {
                entry.session = Some(session);
            }
            state.pending.remove(&session);
            let ticket = next_ticket(&mut state);
            state.active.insert(
                session,
                Active {
                    ticket,
                    turn: 0,
                    opened_by,
                    viewer: viewer.to_string(),
                },
            );
            (Claim { session, ticket }, drop_unfollowed(&mut state))
        };
        self.report(gone);
        Some(claim)
    }

    // Release a reservation that failed before its turn started.
    pub(crate) fn release(&self, claim: &Claim) {
        let mut state = self.state();
        if state
            .active
            .get(&claim.session)
            .is_some_and(|active| active.ticket == claim.ticket)
        {
            state.active.remove(&claim.session);
        }
    }

    // Bind a reserved slot to its turn id (or drop it immediately if `closed: true` already landed), then tell other watchers.
    pub(crate) fn opened(
        &self,
        claim: &Claim,
        viewer: &str,
        turn: i64,
        opened_by: &'static str,
        opening: &str,
        prefix: Option<&str>,
        suffix: Option<&str>,
    ) {
        {
            let mut state = self.state();
            let already_closed = state
                .closed_turns
                .get(&claim.session)
                .copied()
                .is_some_and(|closed| closed >= turn);
            if let Some(active) = state.active.get_mut(&claim.session)
                && active.ticket == claim.ticket
            {
                if already_closed {
                    state.active.remove(&claim.session);
                } else {
                    active.turn = turn;
                }
            }
        }
        if !opening.is_empty() {
            let mut said = json!({"signal": "user", "text": opening});
            with_parts(&mut said, prefix, suffix);
            self.deliver(
                claim.session,
                Frame::new("stream", "signal", said),
                Some(viewer),
                true,
            );
        }
        // A compaction opens with no words of the user's: the other watchers are told it is running so they can mark the round live.
        if opened_by == "compact" {
            let said = json!({"signal": "compact", "turn": turn});
            self.deliver(
                claim.session,
                Frame::new("stream", "signal", said),
                Some(viewer),
                true,
            );
        }
    }

    // Remember who is waiting for the slot, or forget it when the slot is cleared.
    pub(crate) fn mail(&self, conn: u64, session: i64, waiting: Option<&str>) {
        let gone = {
            let mut state = self.state();
            match waiting {
                Some(viewer) => {
                    if let Some(entry) = state.conns.get_mut(&conn) {
                        entry.session = Some(session);
                    }
                    state.pending.insert(session, viewer.to_string());
                }
                None => {
                    state.pending.remove(&session);
                }
            }
            drop_unfollowed(&mut state)
        };
        self.report(gone);
    }

    // The viewer holding the turn may change the session while it runs; a slot left empty by a session nobody watches is claimed by the first write to arrive.
    pub(crate) fn writes(&self, session: i64, viewer: &str) -> bool {
        let mut state = self.state();
        match state.active.get_mut(&session) {
            Some(active) if active.viewer.is_empty() => {
                active.viewer = viewer.to_string();
                true
            }
            Some(active) => active.viewer == viewer,
            None => true,
        }
    }

    // One write's result: every front end watching the session hears the field it changed.
    pub(crate) fn signal(&self, signal: Signal) {
        let Signal {
            session,
            name,
            mut content,
        } = signal;
        if let Some(object) = content.as_object_mut() {
            object.insert("signal".to_string(), json!(name));
        }
        let buffered = matches!(name, "audit" | "audit_done");
        self.deliver(
            session,
            Frame::new("stream", "signal", content),
            None,
            buffered,
        );
    }

    // One line the api has to say, into the session's stream.
    pub(crate) fn notice(&self, session: i64, text: Text) {
        let payload = json!({"session": session, "text": text});
        self.deliver(session, Frame::new("stream", "notice", payload), None, true);
    }

    // The session is gone: its buffer, its turn, and every watcher's claim on it.
    pub(crate) fn close(&self, session: i64) {
        let gone = {
            let mut state = self.state();
            state.buffers.remove(&session);
            state.active.remove(&session);
            state.closed_turns.remove(&session);
            state.pending.remove(&session);
            for entry in state.conns.values_mut() {
                if entry.session == Some(session) {
                    entry.session = None;
                }
            }
            drop_unfollowed(&mut state)
        };
        self.report(gone);
        mem::reclaim();
    }

    // One live moment from the loop.
    fn event(&self, event: Event) {
        let session = event.session;
        let element = match event.element {
            Element::Mailbox {
                turn,
                text,
                prefix,
                suffix,
            } => {
                let writer = self.slot_opened(session, turn);
                let mut said = match &text {
                    Some(text) => json!({"signal": "mailbox", "text": text}),
                    None => json!({"signal": "mailbox"}),
                };
                with_parts(&mut said, prefix.as_deref(), suffix.as_deref());
                match writer {
                    // The writer echoes its own words, so its own copy carries only the lead and tail its block still lacks.
                    Some(writer) => {
                        self.deliver(
                            session,
                            Frame::new("stream", "signal", said),
                            Some(&writer),
                            true,
                        );
                        let mut mine = json!({"signal": "mailbox"});
                        with_parts(&mut mine, prefix.as_deref(), suffix.as_deref());
                        self.send_one(session, &writer, Frame::new("stream", "signal", mine));
                    }
                    None => self.deliver(session, Frame::new("stream", "signal", said), None, true),
                }
                return;
            }
            other => other,
        };

        let (turn, opened_by) = self.turn_of(session);

        match element {
            Element::Stream(stream) => {
                let mut closed_fences = Vec::new();
                let (kind, extra) = match stream {
                    Stream::Text { text, usage } => {
                        closed_fences = self.push_fence(session, "text", &text);
                        ("text", json!({"text": text, "usage": bill(usage)}))
                    }
                    Stream::Thinking { text, usage } => {
                        closed_fences = self.push_fence(session, "thinking", &text);
                        ("thinking", json!({"text": text, "usage": bill(usage)}))
                    }
                    Stream::Arguments {
                        call_id,
                        name,
                        text,
                        usage,
                    } => (
                        "arguments",
                        json!({"call_id": call_id, "name": name, "text": text, "usage": bill(usage)}),
                    ),
                    Stream::Boundary => {
                        self.clear_fences(session);
                        ("boundary", json!({}))
                    }
                    Stream::Wake(text) => ("wake", json!({"text": text})),
                };
                self.stream(session, turn, opened_by, kind, extra);
                for fence in closed_fences {
                    let stains = fence.stains();
                    if !stains.is_empty() {
                        self.stream(
                            session,
                            turn,
                            opened_by,
                            "spans",
                            json!({"target": kind, "spans": lang::spans(&stains)}),
                        );
                    }
                }
            }
            Element::Tool(tool) => {
                self.clear_fences(session);
                let (kind, extra) = match tool {
                    ToolEvent::Start {
                        call_id,
                        name,
                        args,
                        intent,
                    } => (
                        "tool_start",
                        json!({"call_id": call_id, "name": name, "args": args, "intent": intent}),
                    ),
                    ToolEvent::Progress { call_id, text } => {
                        ("tool_progress", json!({"call_id": call_id, "text": text}))
                    }
                    ToolEvent::End {
                        call_id,
                        items,
                        result,
                        memo,
                        duration_ms,
                        truncated,
                    } => (
                        "tool_end",
                        json!({
                            "call_id": call_id,
                            "ok": items,
                            "result": result,
                            "memo": memo,
                            "duration_ms": duration_ms,
                            "truncated": truncated.map(|t| json!({"lines": t.lines, "bytes": t.bytes})),
                        }),
                    ),
                };
                self.stream(session, turn, opened_by, kind, extra);
            }
            Element::Notice(notice) => self.notice(session, notice.text),
            // Handled above: the slot opening names the turn instead of pushing a frame.
            Element::Mailbox { .. } => {}
            Element::Structure {
                turn,
                ranges,
                compact,
                closed,
            } => self.structure(session, turn, ranges, compact, closed),
        }
    }

    // The slot was taken: the writer recorded at write time owns the turn, and an idle session's opener is the slot. A letter taken into a running turn keeps that turn's opener.
    fn slot_opened(&self, session: i64, turn: i64) -> Option<String> {
        let mut state = self.state();
        let viewer = state.pending.remove(&session).filter(|who| !who.is_empty());
        if let Some(active) = state
            .active
            .get(&session)
            .filter(|active| active.turn == turn)
        {
            return Some(active.viewer.clone());
        }
        let ticket = next_ticket(&mut state);
        state.active.insert(
            session,
            Active {
                ticket,
                turn,
                opened_by: "mailbox",
                viewer: viewer.clone().unwrap_or_default(),
            },
        );
        viewer
    }

    // One piece of live output, labelled with the turn and the name that opened it.
    fn stream(
        &self,
        session: i64,
        turn: i64,
        opened_by: &'static str,
        kind: &str,
        mut extra: Value,
    ) {
        if let Some(object) = extra.as_object_mut() {
            object.insert("session".to_string(), json!(session));
            object.insert("turn".to_string(), json!(turn));
            object.insert("kind".to_string(), json!(kind));
        }
        self.deliver(session, Frame::new("stream", opened_by, extra), None, true);
    }

    // A turn's structure goes out: one batch of a running turn, or the turn's last word. Either way the buffer that replayed the turn so far is spent, since what it held is now stored; only the end of the turn gives up its slot. Clear state before delivering so a client reacting to `closed: true` never observes the session as still busy.
    fn structure(
        &self,
        session: i64,
        turn: i64,
        ranges: Vec<[i64; 2]>,
        compact: bool,
        closed: bool,
    ) {
        let (_, opened_by) = {
            let mut state = self.state();
            let entry = state
                .active
                .get(&session)
                .map(|active| (active.turn, active.opened_by))
                .unwrap_or((0, "submit"));
            state.buffers.remove(&session);
            if closed {
                state.fences.retain(|(sid, _), _| *sid != session);
                let entry = state.closed_turns.entry(session).or_insert(turn);
                if turn > *entry {
                    *entry = turn;
                }
                if state
                    .active
                    .get(&session)
                    .is_some_and(|active| active.turn == turn)
                {
                    state.active.remove(&session);
                }
            }
            entry
        };
        let payload = json!({
            "session": session,
            "turn": turn,
            "ranges": ranges,
            "compact": compact,
            "closed": closed,
        });
        self.deliver(
            session,
            Frame::new("stream", opened_by, payload),
            None,
            false,
        );
        mem::reclaim();
    }

    fn push_fence(&self, session: i64, kind: &'static str, text: &str) -> Vec<lang::ClosedFence> {
        self.state()
            .fences
            .entry((session, kind))
            .or_default()
            .push(text)
    }

    fn clear_fences(&self, session: i64) {
        self.state().fences.retain(|(sid, _), _| *sid != session);
    }

    fn turn_of(&self, session: i64) -> (i64, &'static str) {
        self.state()
            .active
            .get(&session)
            .map(|active| (active.turn, active.opened_by))
            .unwrap_or((0, "wake"))
    }

    // One frame for every connection following this session; the issuer never reads its own write.
    // Metadata signals set `buffered = false` so late joiners do not replay changes they already fetch on connect.
    fn deliver(&self, session: i64, frame: Frame, issuer: Option<&str>, buffered: bool) {
        let mut state = self.state();
        let targets: Vec<(u64, Sender<Outgoing>)> = state
            .conns
            .iter()
            .filter(|(_, entry)| entry.session == Some(session))
            .filter(|(_, entry)| match (issuer, entry.viewer.as_deref()) {
                (Some(who), Some(viewer)) => who != viewer,
                _ => true,
            })
            .map(|(id, entry)| (*id, entry.tx.clone()))
            .collect();
        if targets.is_empty() {
            return;
        }
        let frame = Arc::new(frame);
        if buffered {
            state
                .buffers
                .entry(session)
                .or_default()
                .push(Arc::clone(&frame));
        }
        self.fanout(state, targets, frame);
    }

    // One frame for one viewer's connection, never buffered: the writer's own copy of a signal.
    fn send_one(&self, session: i64, viewer: &str, frame: Frame) {
        let state = self.state();
        let targets: Vec<(u64, Sender<Outgoing>)> = state
            .conns
            .iter()
            .filter(|(_, entry)| entry.session == Some(session))
            .filter(|(_, entry)| entry.viewer.as_deref() == Some(viewer))
            .map(|(id, entry)| (*id, entry.tx.clone()))
            .collect();
        self.fanout(state, targets, Arc::new(frame));
    }

    // Hand one frame to the targets, drop the dead connections, and report the sessions that just lost their last watcher.
    fn fanout(
        &self,
        mut state: MutexGuard<'_, State>,
        targets: Vec<(u64, Sender<Outgoing>)>,
        frame: Arc<Frame>,
    ) {
        let mut dead = Vec::new();
        for (id, tx) in targets {
            if tx.send(Outgoing::Frame(Arc::clone(&frame))).is_err() {
                dead.push(id);
            }
        }
        if dead.is_empty() {
            return;
        }
        for id in dead {
            state.conns.remove(&id);
        }
        let gone = drop_unfollowed(&mut state);
        drop(state);
        self.report(gone);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn next_ticket(state: &mut State) -> u64 {
    state.next_ticket = state.next_ticket.wrapping_add(1);
    state.next_ticket
}

// The lead and tail a user line carried; only what is not empty is worth sending.
fn with_parts(said: &mut Value, prefix: Option<&str>, suffix: Option<&str>) {
    if let Some(object) = said.as_object_mut() {
        if let Some(prefix) = prefix.filter(|s| !s.is_empty()) {
            object.insert("prefix".to_string(), json!(prefix));
        }
        if let Some(suffix) = suffix.filter(|s| !s.is_empty()) {
            object.insert("suffix".to_string(), json!(suffix));
        }
    }
}

// One request's bill as a frame carries it; `null` when the piece carries none.
fn bill(usage: Option<Usage>) -> Value {
    match usage {
        Some(u) => json!({
            "prompt": u.prompt,
            "completion": u.completion,
            "cached": u.cached,
            "cache_write": u.cache_write,
            "reasoning": u.reasoning,
        }),
        None => Value::Null,
    }
}

// A session with no watcher left keeps no buffer; and a writer whose own connection no longer follows keeps no slot, so the next write may claim it.
fn drop_unfollowed(state: &mut State) -> Vec<i64> {
    let followed: HashSet<i64> = state
        .conns
        .values()
        .filter_map(|entry| entry.session)
        .collect();
    let gone: Vec<i64> = state.watched.difference(&followed).copied().collect();
    state
        .buffers
        .retain(|session, _| followed.contains(session));
    let watching: HashSet<(i64, String)> = state
        .conns
        .values()
        .filter_map(|entry| entry.session.zip(entry.viewer.clone()))
        .collect();
    for (session, active) in state.active.iter_mut() {
        if !active.viewer.is_empty() && !watching.contains(&(*session, active.viewer.clone())) {
            active.viewer.clear();
        }
    }
    state.watched = followed;
    gone
}
