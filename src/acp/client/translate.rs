// Core ACP client bridge: handshake, IPC frame dispatch, prompt turns, and agent-to-client requests.

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};

use crate::acp::schema::ProtocolVersion;
use crate::acp::schema::v1::{
    self, ClientCapabilities, CreateTerminalParams, FsCapabilities, Implementation,
    InitializeParams, InitializeResult, NewSessionParams, NewSessionResult, PromptParams,
    PromptResult, ReadTextFileParams, RequestPermissionParams, TerminalIdParams,
    WriteTextFileParams, methods,
};
use crate::acp::wire::Wire;
use crate::ipc::contract::{Frame, Text};
use crate::server::config::Config;

use super::events::{apply_session_update, record_prompt_usage};
use super::host::Host;
use super::state::{ActiveTurn, BridgeState, ConnEntry, PendingPermission};

pub struct AcpBridge {
    pub(super) wire: Arc<Wire>,
    host: Arc<Host>,
    pub(super) cfg: Config,
    pub(super) state: Arc<Mutex<BridgeState>>,
    pub version: ProtocolVersion,
}

impl AcpBridge {
    pub fn spawn(command: &str, cwd: &Path, cfg: Config) -> Result<Arc<Self>> {
        let host = Arc::new(Host::new());
        let state = Arc::new(Mutex::new(BridgeState::new(
            "ACP Agent".to_string(),
            Default::default(),
        )));

        let bridge_slot: Arc<Mutex<Option<Arc<Self>>>> = Arc::new(Mutex::new(None));
        let req_slot = Arc::clone(&bridge_slot);
        let notif_slot = Arc::clone(&bridge_slot);

        let wire = Wire::spawn(
            command,
            cwd,
            Arc::new(move |id, method, params| {
                if let Some(b) = req_slot.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                    b.on_agent_request(id, method, params);
                }
            }),
            Arc::new(move |method, params| {
                if let Some(b) = notif_slot.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                    b.on_agent_notification(method, params);
                }
            }),
        )?;

        let init_params = InitializeParams {
            protocol_version: v1::PROTOCOL_VERSION,
            client_capabilities: ClientCapabilities {
                fs: FsCapabilities {
                    read_text_file: true,
                    write_text_file: true,
                },
                terminal: true,
            },
            client_info: Some(Implementation {
                name: "mypi".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                title: Some("MyPi".to_string()),
            }),
        };
        let raw_init = wire
            .call(methods::INITIALIZE, serde_json::to_value(init_params)?)
            .context("ACP initialize handshake failed")?;
        let init: InitializeResult =
            serde_json::from_value(raw_init).context("invalid ACP initialize result")?;
        let version = ProtocolVersion::from_u64(init.protocol_version).unwrap_or(ProtocolVersion::V1);

        {
            let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(info) = &init.agent_info {
                st.agent_name = info.title.clone().unwrap_or_else(|| info.name.clone());
            }
            st.capabilities = init.agent_capabilities;
        }

        let bridge = Arc::new(Self {
            wire,
            host,
            cfg,
            state,
            version,
        });
        *bridge_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(&bridge));

        // Pre-warm one session in the background so TUI opens immediately while model catalog loads.
        let warm_bridge = Arc::clone(&bridge);
        let cwd_str = cwd.to_string_lossy().into_owned();
        let _ = std::thread::Builder::new()
            .name("acp-warm".to_string())
            .spawn(move || {
                if let Ok(raw) = warm_bridge.wire.call(
                    methods::SESSION_NEW,
                    serde_json::to_value(NewSessionParams {
                        cwd: cwd_str.clone(),
                        mcp_servers: Vec::new(),
                    })
                    .unwrap(),
                ) && let Ok(created) = serde_json::from_value::<NewSessionResult>(raw)
                {
                    let mut st = warm_bridge.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.update_catalog_from_session(
                        created.models.as_ref(),
                        &created.config_options,
                    );
                    st.warm_session = Some((cwd_str, created));
                }
            });

        Ok(bridge)
    }

    pub fn connect(&self) -> (u64, Receiver<Arc<Frame>>) {
        let (tx, rx) = mpsc::channel();
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = st.next_conn;
        st.next_conn += 1;
        st.conns.insert(
            id,
            ConnEntry {
                viewer: None,
                session: None,
                tx,
            },
        );
        (id, rx)
    }

    pub fn disconnect(&self, conn_id: u64) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.conns.remove(&conn_id);
    }

    pub fn conn_sender(&self, conn_id: u64) -> Option<mpsc::Sender<Arc<Frame>>> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .conns
            .get(&conn_id)
            .map(|e| e.tx.clone())
    }

    pub fn shutdown(&self) {
        self.host.shutdown();
        self.wire.shutdown();
    }

    pub fn receive(self: &Arc<Self>, conn_id: u64, frame: Frame) -> Option<Frame> {
        match frame.kind.as_str() {
            "register" => self.handle_register(conn_id, &frame),
            "call" => Some(match self.handle_call(&frame) {
                Ok(val) => Frame::reply_to(&frame, val),
                Err(msg) => Frame::error_to(&frame, Text::upstream(msg)),
            }),
            "post" => Some(match self.handle_post(conn_id, &frame) {
                Ok(val) => Frame::reply_to(&frame, val),
                Err(msg) => Frame::error_to(&frame, Text::upstream(msg)),
            }),
            "subscribe" => match self.handle_subscribe(conn_id, &frame) {
                Ok(None) => None,
                Ok(Some(val)) => Some(Frame::reply_to(&frame, val)),
                Err(msg) => Some(Frame::error_to(&frame, Text::upstream(msg))),
            },
            _ => Some(Frame::error_to(
                &frame,
                Text::upstream(format!("unknown frame kind `{}`", frame.kind)),
            )),
        }
    }

    fn handle_register(&self, conn_id: u64, frame: &Frame) -> Option<Frame> {
        match frame.name.as_str() {
            "hello" => {
                let viewer = frame
                    .payload
                    .as_str()
                    .or_else(|| frame.payload.get("viewer").and_then(Value::as_str))
                    .unwrap_or("viewer")
                    .to_string();
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(entry) = st.conns.get_mut(&conn_id) {
                    entry.viewer = Some(viewer);
                }
                Some(Frame::new("register", "opened", json!({ "notices": [] })))
            }
            "bye" => {
                self.disconnect(conn_id);
                None
            }
            _ => None,
        }
    }

    fn handle_subscribe(
        self: &Arc<Self>,
        conn_id: u64,
        frame: &Frame,
    ) -> Result<Option<Value>, String> {
        let ask = &frame.payload;
        match frame.name.as_str() {
            "watch" => {
                let target = ask.get("session").and_then(Value::as_i64);
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(entry) = st.conns.get_mut(&conn_id) {
                    entry.session = target;
                }
                if let Some(sid) = target
                    && let Some(replay) = st.buffers.get(&sid).cloned()
                    && let Some(tx) = st.conns.get(&conn_id).map(|e| e.tx.clone())
                {
                    for f in replay {
                        let _ = tx.send(f);
                    }
                }
                Ok(None)
            }
            "submit" => self.subscribe_submit(conn_id, ask).map(Some),
            "compact" => self.subscribe_compact(conn_id, ask).map(Some),
            other => Err(format!("unsupported ACP subscribe `{other}`")),
        }
    }

    fn subscribe_submit(self: &Arc<Self>, conn_id: u64, ask: &Value) -> Result<Value, String> {
        let session_id = req_i64(ask, "session")?;
        let text = req_str(ask, "text")?.to_string();
        let (acp_id, turn_id) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = st.conns.get_mut(&conn_id) {
                entry.session = Some(session_id);
            }
            let viewer = st
                .conns
                .get(&conn_id)
                .and_then(|e| e.viewer.clone())
                .unwrap_or_default();
            let busy = st
                .sessions
                .get(&session_id)
                .is_some_and(|s| s.active.is_some());
            if busy {
                return Err("session is busy".to_string());
            }
            let turn_id = st.alloc_turn_id();
            let acp_id = {
                let sess = st
                    .sessions
                    .get_mut(&session_id)
                    .ok_or_else(|| format!("unknown session {session_id}"))?;
                sess.active = Some(ActiveTurn::new(turn_id, text.clone(), false));
                sess.acp_id.clone()
            };
            st.deliver(
                session_id,
                Frame::new(
                    "stream",
                    "signal",
                    json!({ "signal": "user", "text": text }),
                ),
                Some(&viewer),
                true,
            );
            (acp_id, turn_id)
        };

        self.spawn_prompt_loop(session_id, acp_id, text)?;
        Ok(json!({ "turn": turn_id }))
    }

    fn subscribe_compact(self: &Arc<Self>, conn_id: u64, ask: &Value) -> Result<Value, String> {
        let session_id = req_i64(ask, "session")?;
        let prompt_text = format_compact_prompt(ask);
        let (acp_id, turn_id) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = st.conns.get_mut(&conn_id) {
                entry.session = Some(session_id);
            }
            let viewer = st
                .conns
                .get(&conn_id)
                .and_then(|e| e.viewer.clone())
                .unwrap_or_default();
            let busy = st
                .sessions
                .get(&session_id)
                .is_some_and(|s| s.active.is_some());
            if busy {
                return Err("session is busy".to_string());
            }
            let turn_id = st.alloc_turn_id();
            let acp_id = {
                let sess = st
                    .sessions
                    .get_mut(&session_id)
                    .ok_or_else(|| format!("unknown session {session_id}"))?;
                let mut turn = ActiveTurn::new(turn_id, String::new(), false);
                turn.compact = true;
                sess.active = Some(turn);
                sess.acp_id.clone()
            };
            st.deliver(
                session_id,
                Frame::new(
                    "stream",
                    "signal",
                    json!({ "signal": "compact", "turn": turn_id }),
                ),
                Some(&viewer),
                true,
            );
            (acp_id, turn_id)
        };

        self.spawn_prompt_loop(session_id, acp_id, prompt_text)?;
        Ok(json!({ "turn": turn_id }))
    }

    pub(super) fn spawn_prompt_loop(
        self: &Arc<Self>,
        session_id: i64,
        acp_id: String,
        prompt_text: String,
    ) -> Result<(), String> {
        let me = Arc::clone(self);
        std::thread::Builder::new()
            .name(format!("acp-prompt-{session_id}"))
            .spawn(move || {
                let mut current_text = prompt_text;
                loop {
                    let params = PromptParams {
                        session_id: acp_id.clone(),
                        prompt: vec![json!({ "type": "text", "text": current_text })],
                    };
                    let res = me
                        .wire
                        .call(methods::SESSION_PROMPT, serde_json::to_value(params).unwrap());
                    let next_text = {
                        let mut st = me.state.lock().unwrap_or_else(|e| e.into_inner());
                        match res {
                            Ok(raw) => {
                                if let Ok(pr) = serde_json::from_value::<PromptResult>(raw) {
                                    record_prompt_usage(&mut st, session_id, &pr);
                                }
                            }
                            Err(err) => {
                                st.deliver(
                                    session_id,
                                    Frame::new(
                                        "stream",
                                        "notice",
                                        json!({
                                            "session": session_id,
                                            "text": Text::upstream(format!("{err:#}")),
                                        }),
                                    ),
                                    None,
                                    true,
                                );
                            }
                        }
                        if let Some((tid, ranges, compact)) = st.commit_active_turn(session_id) {
                            let stream_name = if compact { "compact" } else { "submit" };
                            st.deliver(
                                session_id,
                                Frame::new(
                                    "stream",
                                    stream_name,
                                    json!({
                                        "session": session_id,
                                        "turn": tid,
                                        "ranges": ranges,
                                        "compact": compact,
                                        "closed": true,
                                    }),
                                ),
                                None,
                                false,
                            );
                        }
                        take_mailbox_for_next_turn(&mut st, session_id)
                    };
                    match next_text {
                        Some(text) => current_text = text,
                        None => break,
                    }
                }
            })
            .map_err(|e| format!("cannot start prompt thread: {e}"))?;
        Ok(())
    }

    fn on_agent_request(&self, id: Value, method: String, params: Value) {
        let result: Result<Value> = match method.as_str() {
            methods::FS_READ_TEXT_FILE => serde_json::from_value::<ReadTextFileParams>(params)
                .map_err(Into::into)
                .and_then(|p| self.host.read_text_file(p)),
            methods::FS_WRITE_TEXT_FILE => serde_json::from_value::<WriteTextFileParams>(params)
                .map_err(Into::into)
                .and_then(|p| self.host.write_text_file(p)),
            methods::TERMINAL_CREATE => serde_json::from_value::<CreateTerminalParams>(params)
                .map_err(Into::into)
                .and_then(|p| self.host.terminal_create(p)),
            methods::TERMINAL_OUTPUT => serde_json::from_value::<TerminalIdParams>(params)
                .map_err(Into::into)
                .and_then(|p| self.host.terminal_output(p)),
            methods::TERMINAL_WAIT_FOR_EXIT => serde_json::from_value::<TerminalIdParams>(params)
                .map_err(Into::into)
                .and_then(|p| self.host.terminal_wait_for_exit(p)),
            methods::TERMINAL_KILL => serde_json::from_value::<TerminalIdParams>(params)
                .map_err(Into::into)
                .and_then(|p| self.host.terminal_kill(p)),
            methods::TERMINAL_RELEASE => serde_json::from_value::<TerminalIdParams>(params)
                .map_err(Into::into)
                .and_then(|p| self.host.terminal_release(p)),
            methods::SESSION_REQUEST_PERMISSION => self.handle_permission_request(params),
            methods::ELICITATION_CREATE => Ok(json!({ "action": "decline" })),
            _ => {
                let _ = self
                    .wire
                    .respond_err(id, -32601, &format!("method `{method}` not supported"));
                return;
            }
        };
        match result {
            Ok(val) => {
                let _ = self.wire.respond_ok(id, val);
            }
            Err(err) => {
                let _ = self.wire.respond_err(id, -32000, &format!("{err:#}"));
            }
        }
    }

    fn handle_permission_request(&self, params: Value) -> Result<Value> {
        let req: RequestPermissionParams = serde_json::from_value(params)?;
        let (tx, rx) = mpsc::channel();
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let Some(&session_id) = st.acp_to_id.get(&req.session_id) else {
                return Ok(json!({ "outcome": { "outcome": "cancelled" } }));
            };
            let has_watcher = st.conns.values().any(|c| c.session == Some(session_id));
            if !has_watcher {
                return Ok(json!({ "outcome": { "outcome": "cancelled" } }));
            }
            let audit_id = st.alloc_audit_id();
            let tool = req
                .tool_call
                .get("title")
                .or_else(|| req.tool_call.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("tool")
                .to_string();
            let detail = req
                .tool_call
                .get("rawInput")
                .map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
                .unwrap_or_default();
            st.permissions.insert(
                audit_id.clone(),
                PendingPermission {
                    session: session_id,
                    options: req.options,
                    reply_tx: tx,
                },
            );
            st.deliver(
                session_id,
                Frame::new(
                    "stream",
                    "signal",
                    json!({
                        "signal": "audit",
                        "id": audit_id,
                        "tool": tool,
                        "reasons": ["ACP permission request"],
                        "detail": detail,
                        "patterns": [],
                        "spans": Value::Null,
                    }),
                ),
                None,
                true,
            );
        }
        rx.recv().map_err(|_| anyhow!("permission prompt cancelled"))
    }

    fn on_agent_notification(&self, method: String, params: Value) {
        if method != methods::SESSION_UPDATE {
            return;
        }
        let Some(acp_id) = params.get("sessionId").and_then(Value::as_str) else {
            return;
        };
        let Some(update) = params.get("update") else {
            return;
        };
        let Some(kind) = update.get("sessionUpdate").and_then(Value::as_str) else {
            return;
        };

        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(&session_id) = st.acp_to_id.get(acp_id) else {
            return;
        };
        apply_session_update(&mut st, session_id, kind, update);
    }
}

pub(super) fn req_str<'a>(val: &'a Value, key: &str) -> Result<&'a str, String> {
    val.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string `{key}`"))
}

pub(super) fn opt_str<'a>(val: &'a Value, key: &str) -> Option<&'a str> {
    val.get(key).and_then(Value::as_str)
}

pub(super) fn req_i64(val: &Value, key: &str) -> Result<i64, String> {
    val.get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("missing integer `{key}`"))
}

pub(super) fn parse_ranges(val: &Value) -> Result<Vec<[i64; 2]>, String> {
    let arr = val
        .get("ranges")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing `ranges`".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let pair = item
            .as_array()
            .filter(|p| p.len() == 2)
            .ok_or_else(|| "invalid range entry".to_string())?;
        let lo = pair[0]
            .as_i64()
            .ok_or_else(|| "invalid range lo".to_string())?;
        let hi = pair[1]
            .as_i64()
            .ok_or_else(|| "invalid range hi".to_string())?;
        out.push([lo, hi]);
    }
    Ok(out)
}

fn take_mailbox_for_next_turn(st: &mut BridgeState, session_id: i64) -> Option<String> {
    let (text, viewer) = st.sessions.get_mut(&session_id)?.mailbox.take()?;
    let turn_id = st.alloc_turn_id();
    if let Some(sess) = st.sessions.get_mut(&session_id) {
        sess.active = Some(ActiveTurn::new(turn_id, text.clone(), false));
    }
    match viewer.as_deref() {
        Some(who) => {
            st.deliver(
                session_id,
                Frame::new(
                    "stream",
                    "signal",
                    json!({ "signal": "mailbox", "text": text }),
                ),
                Some(who),
                true,
            );
            st.deliver_one(
                session_id,
                who,
                Frame::new("stream", "signal", json!({ "signal": "mailbox" })),
            );
        }
        None => st.deliver(
            session_id,
            Frame::new(
                "stream",
                "signal",
                json!({ "signal": "mailbox", "text": text }),
            ),
            None,
            true,
        ),
    }
    Some(text)
}

fn format_compact_prompt(ask: &Value) -> String {
    let mut out = String::from("/compact");
    if let Some(ret) = ask.get("retention").and_then(Value::as_object) {
        if let Some(chars) = ret.get("chars").and_then(Value::as_u64) {
            let k = chars.div_ceil(1000).max(1);
            out.push_str(&format!(" {k}k"));
        } else if let Some(blocks) = ret.get("blocks").and_then(Value::as_u64) {
            out.push_str(&format!(" {blocks}"));
        }
    }
    if let Some(focus) = opt_str(ask, "focus").map(str::trim).filter(|s| !s.is_empty()) {
        out.push(' ');
        out.push_str(focus);
    }
    out
}
