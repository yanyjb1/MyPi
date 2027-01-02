// In-memory session table, turn/block ledger, connection fanout, and pending permission bridge.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use serde_json::{Value, json};

use crate::acp::schema::v1::{
    AgentCapabilities, ModelInfo, NewSessionResult, PermissionOption, SessionConfigOption,
};
use crate::ipc::contract::{Frame, Outgoing};
use crate::platform::time;

pub const ACP_PROVIDER: &str = "acp";

pub struct ConnEntry {
    pub viewer: Option<String>,
    pub session: Option<i64>,
    pub tx: Sender<Outgoing>,
}

#[derive(Debug, Clone)]
pub struct TurnRecord {
    pub turn_id: i64,
    pub ranges: Vec<[i64; 2]>,
    pub compact: bool,
}

#[derive(Debug, Clone)]
pub struct ActiveTool {
    pub call_id: String,
    pub name: String,
    pub args: String,
    pub intent: String,
    pub output: String,
    pub memo: Option<String>,
    pub ok: Option<bool>,
    pub started_ms: u128,
}

#[derive(Debug, Clone)]
pub struct ActiveTurn {
    pub turn_id: i64,
    pub user_text: String,
    pub thinking: String,
    pub text: String,
    pub tools: Vec<ActiveTool>,
    pub tool_index: HashMap<String, usize>,
    pub replaying: bool,
    pub compact: bool,
}

impl ActiveTurn {
    pub fn new(turn_id: i64, user_text: String, replaying: bool) -> Self {
        Self {
            turn_id,
            user_text,
            thinking: String::new(),
            text: String::new(),
            tools: Vec::new(),
            tool_index: HashMap::new(),
            replaying,
            compact: false,
        }
    }

    pub fn stream_name(&self) -> &'static str {
        if self.compact { "compact" } else { "submit" }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SessionUsage {
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cached_tokens: i64,
    pub cache_write_tokens: i64,
    pub context_used: Option<u64>,
    pub context_size: Option<u64>,
    pub usd: f64,
    pub cny: f64,
}

pub struct PendingPermission {
    pub session: i64,
    pub options: Vec<PermissionOption>,
    pub reply_tx: Sender<Value>,
}

pub struct AcpSession {
    pub id: i64,
    pub acp_id: String,
    pub cwd: String,
    pub name: Option<String>,
    pub started_at: String,
    pub updated_at: Option<String>,
    pub model_id: String,
    pub effort: Option<String>,
    pub mode_id: Option<String>,
    pub config_options: Vec<SessionConfigOption>,
    pub turns: Vec<TurnRecord>,
    pub blocks: BTreeMap<i64, Value>,
    pub todo: Vec<Value>,
    pub usage: SessionUsage,
    pub active: Option<ActiveTurn>,
    pub mailbox: Option<(String, Option<String>)>,
    pub loaded: bool,
}

impl AcpSession {
    pub fn meta_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "started_at": self.started_at,
            "cwd": self.cwd,
            "provider": ACP_PROVIDER,
            "model": self.model_id,
            "anchor": Value::Null,
            "meta": Value::Null,
            "parent": Value::Null,
        })
    }

    pub fn structure_json(&self) -> Value {
        Value::Array(
            self.turns
                .iter()
                .map(|t| {
                    json!({
                        "turn": t.turn_id,
                        "ranges": t.ranges,
                        "compact": t.compact,
                    })
                })
                .collect(),
        )
    }

    pub fn latest_blocks(&self, max: usize) -> Vec<Value> {
        let len = self.blocks.len();
        let skip = len.saturating_sub(max);
        self.blocks.values().skip(skip).cloned().collect()
    }

    pub fn blocks_in_ranges(&self, ranges: &[[i64; 2]]) -> Vec<Value> {
        let mut out = Vec::new();
        for &[lo, hi] in ranges {
            for (_, block) in self.blocks.range(lo..=hi) {
                out.push(block.clone());
            }
        }
        out
    }

    pub fn sync_from_config_options(&mut self) {
        for opt in &self.config_options {
            let cat = opt.category.as_deref().unwrap_or(opt.id.as_str());
            if let Some(cur) = opt.current_str() {
                match cat {
                    "model" => self.model_id = cur.to_string(),
                    "thought_level" => self.effort = Some(cur.to_string()),
                    "mode" => self.mode_id = Some(cur.to_string()),
                    _ => {}
                }
            }
        }
    }

    pub fn config_id_for(&self, category: &str) -> Option<String> {
        self.config_options
            .iter()
            .find(|o| o.category.as_deref() == Some(category) || o.id == category)
            .map(|o| o.id.clone())
    }
}

pub struct BridgeState {
    pub agent_name: String,
    pub capabilities: AgentCapabilities,
    pub available_models: Vec<ModelInfo>,
    pub default_model_id: String,
    pub default_efforts: Vec<String>,
    pub warm_session: Option<(String, NewSessionResult)>,
    pub conns: HashMap<u64, ConnEntry>,
    pub sessions: HashMap<i64, AcpSession>,
    pub acp_to_id: HashMap<String, i64>,
    pub buffers: HashMap<i64, Vec<Arc<Frame>>>,
    pub permissions: HashMap<String, PendingPermission>,
    pub next_conn: u64,
    pub next_session: i64,
    pub next_turn: i64,
    pub next_block: i64,
    pub next_audit: u64,
}

impl BridgeState {
    pub fn new(agent_name: String, capabilities: AgentCapabilities) -> Self {
        Self {
            agent_name,
            capabilities,
            available_models: Vec::new(),
            default_model_id: "default".to_string(),
            default_efforts: Vec::new(),
            warm_session: None,
            conns: HashMap::new(),
            sessions: HashMap::new(),
            acp_to_id: HashMap::new(),
            buffers: HashMap::new(),
            permissions: HashMap::new(),
            next_conn: 1,
            next_session: 1,
            next_turn: 1,
            next_block: 1,
            next_audit: 1,
        }
    }

    pub fn alloc_session_id(&mut self) -> i64 {
        let id = self.next_session;
        self.next_session += 1;
        id
    }

    pub fn alloc_turn_id(&mut self) -> i64 {
        let id = self.next_turn;
        self.next_turn += 1;
        id
    }

    pub fn alloc_block_id(&mut self) -> i64 {
        let id = self.next_block;
        self.next_block += 1;
        id
    }

    pub fn alloc_audit_id(&mut self) -> String {
        let id = format!("a{}", self.next_audit);
        self.next_audit += 1;
        id
    }

    // Deliver a live frame to every connection watching `session`, optionally buffering for late joiners.
    pub fn deliver(&mut self, session: i64, frame: Frame, issuer: Option<&str>, buffered: bool) {
        let frame = Arc::new(frame);
        if buffered {
            self.buffers
                .entry(session)
                .or_default()
                .push(Arc::clone(&frame));
        }
        let mut dead = Vec::new();
        for (&id, entry) in &self.conns {
            if entry.session != Some(session) {
                continue;
            }
            if let (Some(who), Some(viewer)) = (issuer, entry.viewer.as_deref())
                && who == viewer
            {
                continue;
            }
            if entry.tx.send(Outgoing::Frame(Arc::clone(&frame))).is_err() {
                dead.push(id);
            }
        }
        for id in dead {
            self.conns.remove(&id);
        }
    }

    // Deliver a live frame to one specific viewer watching `session`, never buffered.
    pub fn deliver_one(&mut self, session: i64, viewer: &str, frame: Frame) {
        let frame = Arc::new(frame);
        let mut dead = Vec::new();
        for (&id, entry) in &self.conns {
            if entry.session == Some(session)
                && entry.viewer.as_deref() == Some(viewer)
                && entry.tx.send(Outgoing::Frame(Arc::clone(&frame))).is_err()
            {
                dead.push(id);
            }
        }
        for id in dead {
            self.conns.remove(&id);
        }
    }

    // Finalize the active turn on `session`, persist its blocks in memory, and return `(turn_id, ranges, compact)`.
    pub fn commit_active_turn(&mut self, session_id: i64) -> Option<(i64, Vec<[i64; 2]>, bool)> {
        let active = self.sessions.get_mut(&session_id)?.active.take()?;
        let ts = time::now_stamp();
        let mut ids = Vec::new();

        if !active.compact && !active.user_text.is_empty() {
            let bid = self.alloc_block_id();
            ids.push(bid);
            self.sessions.get_mut(&session_id)?.blocks.insert(
                bid,
                json!({
                    "id": bid,
                    "kind": "user",
                    "content": active.user_text,
                    "ts": ts,
                }),
            );
        }

        if !active.thinking.is_empty() {
            let bid = self.alloc_block_id();
            ids.push(bid);
            self.sessions.get_mut(&session_id)?.blocks.insert(
                bid,
                json!({
                    "id": bid,
                    "kind": "reasoning",
                    "content": active.thinking,
                    "ts": ts,
                }),
            );
        }

        for tool in active.tools {
            let req_id = self.alloc_block_id();
            ids.push(req_id);
            self.sessions.get_mut(&session_id)?.blocks.insert(
                req_id,
                json!({
                    "id": req_id,
                    "kind": "tool_request",
                    "call_id": tool.call_id,
                    "name": tool.name,
                    "args": tool.args,
                    "intent": tool.intent,
                    "ts": ts,
                }),
            );
            let res_id = self.alloc_block_id();
            ids.push(res_id);
            let ok_flag = tool.ok.unwrap_or(true);
            let ok_items = if ok_flag {
                json!([{ "ok": true }])
            } else {
                json!([{ "ok": false, "error": tool.output }])
            };
            self.sessions.get_mut(&session_id)?.blocks.insert(
                res_id,
                json!({
                    "id": res_id,
                    "kind": "tool_result",
                    "call_id": tool.call_id,
                    "ok": ok_items,
                    "result": tool.output,
                    "memo": tool.memo,
                    "ts": ts,
                }),
            );
        }

        if !active.text.is_empty() {
            let bid = self.alloc_block_id();
            ids.push(bid);
            self.sessions.get_mut(&session_id)?.blocks.insert(
                bid,
                json!({
                    "id": bid,
                    "kind": "assistant",
                    "content": active.text,
                    "ts": ts,
                }),
            );
        }

        let ranges = if let (Some(&lo), Some(&hi)) = (ids.first(), ids.last()) {
            vec![[lo, hi]]
        } else {
            Vec::new()
        };
        if let Some(sess) = self.sessions.get_mut(&session_id) {
            sess.updated_at = Some(ts);
            sess.turns.push(TurnRecord {
                turn_id: active.turn_id,
                ranges: ranges.clone(),
                compact: active.compact,
            });
        }
        self.buffers.remove(&session_id);
        Some((active.turn_id, ranges, active.compact))
    }

    pub fn update_catalog_from_session(
        &mut self,
        models: Option<&crate::acp::schema::v1::SessionModelState>,
        config_options: &[SessionConfigOption],
    ) {
        let mut from_config = false;
        for opt in config_options {
            let cat = opt.category.as_deref().unwrap_or(opt.id.as_str());
            if cat == "model" {
                let opts = opt.select_options();
                if !opts.is_empty() {
                    self.available_models = opts
                        .into_iter()
                        .map(|o| ModelInfo {
                            model_id: o.value,
                            name: o.name,
                            description: o.description,
                        })
                        .collect();
                    from_config = true;
                }
                if let Some(cur) = opt.current_str() {
                    self.default_model_id = cur.to_string();
                }
            }
            if cat == "thought_level" {
                let opts = opt.select_options();
                if !opts.is_empty() {
                    self.default_efforts = opts.into_iter().map(|o| o.value).collect();
                }
            }
        }
        if !from_config && let Some(ms) = models {
            if !ms.available_models.is_empty() {
                self.available_models = ms.available_models.clone();
            }
            if !ms.current_model_id.is_empty() {
                self.default_model_id = ms.current_model_id.clone();
            }
        }
    }
}
