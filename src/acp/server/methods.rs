// Standard ACP v1 client-to-agent request and notification handlers backed by MyPi IPC.

use std::collections::{BTreeMap, HashSet};
use std::sync::mpsc;

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

use crate::acp::schema::v1::{
    self, AgentCapabilities, CancelParams, Implementation, InitializeResult, ListSessionsParams,
    ListSessionsResult, LoadSessionParams, ModelInfo, NewSessionParams, NewSessionResult,
    PromptParams, PromptResult, SessionCapabilities, SessionConfigOption, SessionInfo,
    SessionModelState, SetConfigOptionParams, SetConfigOptionResult, SetTitleParams, methods,
    tool_kind_for,
};

use super::bridge::ServerBridge;
use super::events::is_tool_ok;
use super::state::ActivePrompt;

impl ServerBridge {
    pub(super) fn handle_request(&self, method: &str, params: Value) -> Result<Value> {
        match method {
            methods::INITIALIZE => Ok(self.rpc_initialize()?),
            methods::SESSION_NEW => {
                let p: NewSessionParams = serde_json::from_value(params)?;
                self.rpc_session_new(p)
            }
            methods::SESSION_LIST => {
                let p: ListSessionsParams = serde_json::from_value(params).unwrap_or_default();
                self.rpc_session_list(p)
            }
            methods::SESSION_LOAD => {
                let p: LoadSessionParams = serde_json::from_value(params)?;
                self.rpc_session_load(p)
            }
            methods::SESSION_CLOSE => {
                let sid = parse_session_id(&params)?;
                self.rpc_session_close(sid)
            }
            methods::SESSION_DELETE => {
                let sid = parse_session_id(&params)?;
                self.rpc_session_delete(sid)
            }
            methods::SESSION_SET_TITLE => {
                let p: SetTitleParams = serde_json::from_value(params)?;
                self.rpc_session_set_title(p)
            }
            methods::SESSION_SET_CONFIG_OPTION => {
                let p: SetConfigOptionParams = serde_json::from_value(params)?;
                self.rpc_session_set_config_option(p)
            }
            methods::SESSION_PROMPT => {
                let p: PromptParams = serde_json::from_value(params)?;
                self.rpc_session_prompt(p)
            }
            other => bail!("method `{other}` not supported"),
        }
    }

    pub(super) fn handle_notification(&self, method: &str, params: Value) {
        if method == methods::SESSION_CANCEL
            && let Ok(p) = serde_json::from_value::<CancelParams>(params)
            && let Ok(sid) = p.session_id.parse::<i64>()
        {
            {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(active) = st.active.get_mut(&sid) {
                    active.cancelled = true;
                }
            }
            let _ = self.ipc.post("interrupt", json!({ "session": sid }));
        }
    }

    fn rpc_initialize(&self) -> Result<Value> {
        let res = InitializeResult {
            protocol_version: v1::PROTOCOL_VERSION as u64,
            agent_capabilities: AgentCapabilities {
                load_session: true,
                session_capabilities: SessionCapabilities {
                    list: Some(json!({})),
                    load: Some(json!({})),
                    resume: None,
                    close: Some(json!({})),
                    delete: Some(json!({})),
                    fork: None,
                },
                prompt_capabilities: json!({
                    "image": false,
                    "audio": false,
                    "embeddedContext": true,
                }),
                meta: None,
            },
            agent_info: Some(Implementation {
                name: "mypi".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                title: Some("MyPi".to_string()),
            }),
            auth_methods: Vec::new(),
        };
        Ok(serde_json::to_value(res)?)
    }

    fn rpc_session_new(&self, params: NewSessionParams) -> Result<Value> {
        let cwd = if params.cwd.trim().is_empty() {
            std::env::current_dir()?.to_string_lossy().into_owned()
        } else {
            params.cwd
        };
        let reply = self.ipc.post("init", json!({ "cwd": cwd }))?;
        let sid = reply
            .get("session")
            .and_then(Value::as_i64)
            .ok_or_else(|| anyhow!("missing session id from MyPi server"))?;
        self.watch_session(Some(sid))?;
        let (models, config_options) = self.session_catalog(sid, Some(&cwd));
        let res = NewSessionResult {
            session_id: sid.to_string(),
            models,
            modes: None,
            config_options,
        };
        Ok(serde_json::to_value(res)?)
    }

    fn rpc_session_list(&self, params: ListSessionsParams) -> Result<Value> {
        let ask = match params.cwd {
            Some(dir) if !dir.is_empty() => json!({ "under": dir }),
            _ => json!({}),
        };
        let reply = self.ipc.call("sessions", ask)?;
        let rows = reply
            .get("rows")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let sessions = rows
            .into_iter()
            .filter_map(|row| {
                let id = row
                    .get("active_session")
                    .or_else(|| row.get("id"))
                    .and_then(Value::as_i64)?;
                let cwd = row
                    .get("cwd")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let title = row
                    .get("name")
                    .or_else(|| row.get("first_user"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let updated_at = row
                    .get("last_ts")
                    .or_else(|| row.get("started_at"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                Some(SessionInfo {
                    session_id: id.to_string(),
                    cwd,
                    title,
                    updated_at,
                })
            })
            .collect();
        Ok(serde_json::to_value(ListSessionsResult {
            sessions,
            next_cursor: None,
        })?)
    }

    fn rpc_session_load(&self, params: LoadSessionParams) -> Result<Value> {
        let sid: i64 = params
            .session_id
            .parse()
            .map_err(|_| anyhow!("invalid sessionId `{}`", params.session_id))?;
        let init = self.ipc.call("init", json!({ "session": sid }))?;
        let mut by_id: BTreeMap<i64, Value> = BTreeMap::new();
        if let Some(blocks) = init.get("blocks").and_then(Value::as_array) {
            for b in blocks {
                if let Some(id) = b.get("id").and_then(Value::as_i64) {
                    by_id.insert(id, b.clone());
                }
            }
        }
        let have: HashSet<i64> = by_id.keys().copied().collect();
        let missing = collect_missing_ranges(init.get("structure"), &have);
        if !missing.is_empty()
            && let Ok(extra) = self
                .ipc
                .call("blocks", json!({ "session": sid, "ranges": missing }))
            && let Some(blocks) = extra.get("blocks").and_then(Value::as_array)
        {
            for b in blocks {
                if let Some(id) = b.get("id").and_then(Value::as_i64) {
                    by_id.insert(id, b.clone());
                }
            }
        }
        let sid_str = sid.to_string();
        for block in by_id.values() {
            self.replay_block(&sid_str, block);
        }
        self.watch_session(Some(sid))?;
        self.emit_usage_update(sid);
        self.emit_available_commands(&sid_str);
        let cwd = (!params.cwd.is_empty()).then_some(params.cwd.as_str());
        let (models, config_options) = self.session_catalog(sid, cwd);
        let res = NewSessionResult {
            session_id: sid_str,
            models,
            modes: None,
            config_options,
        };
        Ok(serde_json::to_value(res)?)
    }

    fn rpc_session_close(&self, sid: i64) -> Result<Value> {
        let should_unwatch = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.watched == Some(sid)
        };
        if should_unwatch {
            self.watch_session(None)?;
        }
        Ok(json!({}))
    }

    fn rpc_session_delete(&self, sid: i64) -> Result<Value> {
        let _ = self.rpc_session_close(sid);
        self.ipc.post("delete", json!({ "session": sid }))?;
        Ok(json!({}))
    }

    fn rpc_session_set_title(&self, params: SetTitleParams) -> Result<Value> {
        let sid: i64 = params
            .session_id
            .parse()
            .map_err(|_| anyhow!("invalid sessionId `{}`", params.session_id))?;
        self.ipc.post(
            "meta",
            json!({
                "name": "name",
                "content": { "session": sid, "name": params.title },
            }),
        )?;
        Ok(json!({}))
    }

    fn rpc_session_set_config_option(&self, params: SetConfigOptionParams) -> Result<Value> {
        let sid: i64 = params
            .session_id
            .parse()
            .map_err(|_| anyhow!("invalid sessionId `{}`", params.session_id))?;
        let value = params
            .value
            .as_str()
            .ok_or_else(|| anyhow!("config option value must be a string"))?;
        match params.config_id.as_str() {
            "model" => {
                let (provider, model) = value
                    .split_once(':')
                    .ok_or_else(|| anyhow!("model id must be `<provider>:<id>`, got `{value}`"))?;
                self.ipc.post(
                    "meta",
                    json!({
                        "name": "switch",
                        "content": {
                            "session": sid,
                            "model": { "provider": provider, "model": model },
                        },
                    }),
                )?;
            }
            "thought_level" => {
                self.ipc.post(
                    "meta",
                    json!({
                        "name": "effort",
                        "content": { "session": sid, "effort": value },
                    }),
                )?;
            }
            other => bail!("unsupported config option `{other}`"),
        }
        let (_, config_options) = self.session_catalog(sid, None);
        Ok(serde_json::to_value(SetConfigOptionResult {
            config_options,
        })?)
    }

    fn rpc_session_prompt(&self, params: PromptParams) -> Result<Value> {
        let sid: i64 = params
            .session_id
            .parse()
            .map_err(|_| anyhow!("invalid sessionId `{}`", params.session_id))?;
        let text: String = params
            .prompt
            .iter()
            .map(v1::content_text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if text.is_empty() {
            bail!("prompt has no text content");
        }
        self.watch_session(Some(sid))?;

        let compact_req = parse_compact_command(&text);
        let (done_tx, done_rx) = mpsc::channel();
        let compaction_id = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.active.contains_key(&sid) {
                bail!("session {sid} is busy");
            }
            let cid = compact_req.as_ref().map(|_| {
                st.next_compaction += 1;
                format!("cmp-{sid}-{}", st.next_compaction)
            });
            st.active.insert(
                sid,
                ActivePrompt {
                    cancelled: false,
                    compaction_id: cid.clone(),
                    usage: Default::default(),
                    done_tx,
                },
            );
            cid
        };

        let sid_str = sid.to_string();
        if let Some((retention, focus)) = compact_req {
            if let Some(cid) = &compaction_id {
                self.emit_update(
                    &sid_str,
                    json!({
                        "sessionUpdate": "compaction_update",
                        "compactionId": cid,
                        "status": "in_progress",
                    }),
                );
            }
            let mut ask = json!({ "session": sid, "focus": focus });
            if let Some(ret) = retention {
                ask["retention"] = ret;
            }
            if let Err(err) = self.ipc.subscribe("compact", ask) {
                self.state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .active
                    .remove(&sid);
                if let Some(cid) = &compaction_id {
                    self.emit_update(
                        &sid_str,
                        json!({
                            "sessionUpdate": "compaction_update",
                            "compactionId": cid,
                            "status": "failed",
                        }),
                    );
                }
                return Err(err);
            }
        } else if let Err(err) = self
            .ipc
            .subscribe("submit", json!({ "session": sid, "text": text }))
        {
            self.state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .active
                .remove(&sid);
            return Err(err);
        }

        let outcome = done_rx
            .recv()
            .map_err(|_| anyhow!("prompt interrupted before completion"))?;
        if let Some(cid) = &compaction_id {
            let status = if outcome.stop_reason == "cancelled" {
                "cancelled"
            } else {
                "completed"
            };
            self.emit_update(
                &sid_str,
                json!({
                    "sessionUpdate": "compaction_update",
                    "compactionId": cid,
                    "status": status,
                }),
            );
        }
        self.emit_usage_update(sid);
        Ok(serde_json::to_value(PromptResult {
            stop_reason: outcome.stop_reason,
            usage: outcome.usage,
            meta: None,
        })?)
    }

    pub(super) fn emit_available_commands(&self, sid_str: &str) {
        self.emit_update(
            sid_str,
            json!({
                "sessionUpdate": "available_commands_update",
                "availableCommands": [
                    {
                        "name": "compact",
                        "description": "Compact conversation history into a summary",
                        "input": { "hint": "[<blocks>|<chars>k] [focus]" },
                    }
                ],
            }),
        );
    }

    fn emit_usage_update(&self, sid: i64) {
        let Ok(usage) = self.ipc.call("usage", json!({ "session": sid })) else {
            return;
        };
        let used = usage.get("context").and_then(Value::as_u64);
        let usd = usage.get("usd").and_then(Value::as_f64).unwrap_or(0.0);
        let cny = usage.get("cny").and_then(Value::as_f64).unwrap_or(0.0);
        let size = self.model_context_window(sid);

        let mut update = json!({ "sessionUpdate": "usage_update" });
        if let Some(u) = used {
            update["used"] = json!(u);
        }
        if let Some(s) = size {
            update["size"] = json!(s);
        }
        if usd > 0.0 {
            update["cost"] = json!({ "amount": usd, "currency": "USD" });
        } else if cny > 0.0 {
            update["cost"] = json!({ "amount": cny, "currency": "CNY" });
        }
        if used.is_some() || size.is_some() || usd > 0.0 || cny > 0.0 {
            self.emit_update(&sid.to_string(), update);
        }
    }

    fn model_context_window(&self, sid: i64) -> Option<u64> {
        let meta = self.ipc.call("meta", json!({ "session": sid })).ok()?;
        let p = meta.get("provider").and_then(Value::as_str)?;
        let m = meta.get("model").and_then(Value::as_str)?;
        let cfg = self
            .ipc
            .call("config", json!({ "key": format!("models.model.{p}:{m}") }))
            .ok()?;
        cfg.get("value")
            .and_then(|v| v.get("contextWindow"))
            .and_then(Value::as_u64)
            .filter(|&w| w > 0)
    }

    fn watch_session(&self, sid: Option<i64>) -> Result<()> {
        self.ipc.watch(sid)?;
        self.state.lock().unwrap_or_else(|e| e.into_inner()).watched = sid;
        Ok(())
    }

    fn session_catalog(
        &self,
        sid: i64,
        cwd: Option<&str>,
    ) -> (Option<SessionModelState>, Vec<SessionConfigOption>) {
        let meta = self.ipc.call("meta", json!({ "session": sid })).ok();
        let current_model = meta
            .as_ref()
            .and_then(|m| {
                let p = m.get("provider").and_then(Value::as_str)?;
                let id = m.get("model").and_then(Value::as_str)?;
                Some(format!("{p}:{id}"))
            })
            .unwrap_or_default();

        let pools_ask = match cwd {
            Some(dir) if !dir.is_empty() => json!({ "session": sid, "cwd": dir }),
            _ => json!({ "session": sid }),
        };
        let available_models: Vec<ModelInfo> = self
            .ipc
            .call("pools", pools_ask)
            .ok()
            .and_then(|p| p.get("models").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|m| {
                let addr = m.get("address").and_then(Value::as_str)?.to_string();
                let name = m
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(&addr)
                    .to_string();
                Some(ModelInfo {
                    model_id: addr,
                    name,
                    description: None,
                })
            })
            .collect();

        let mut config_options = Vec::new();
        if !available_models.is_empty() {
            let model_opts: Vec<Value> = available_models
                .iter()
                .map(|m| json!({ "value": m.model_id, "name": m.name }))
                .collect();
            config_options.push(SessionConfigOption {
                id: "model".to_string(),
                name: "Model".to_string(),
                category: Some("model".to_string()),
                kind: "select".to_string(),
                current_value: (!current_model.is_empty()).then(|| Value::String(current_model.clone())),
                options: model_opts,
            });
        }

        if !current_model.is_empty()
            && let Ok(cfg) = self
                .ipc
                .call("config", json!({ "key": format!("models.model.{current_model}") }))
            && let Some(efforts) = cfg
                .get("value")
                .and_then(|v| v.get("reasoningEfforts"))
                .and_then(Value::as_array)
            && !efforts.is_empty()
        {
            let mut opts: Vec<Value> = vec![json!({ "value": "auto", "name": "auto" })];
            for e in efforts {
                if let Some(s) = e.as_str() {
                    opts.push(json!({ "value": s, "name": s }));
                }
            }
            let current_effort = self
                .ipc
                .call("init", json!({ "session": sid }))
                .ok()
                .and_then(|v| v.get("effort").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_else(|| "auto".to_string());
            config_options.push(SessionConfigOption {
                id: "thought_level".to_string(),
                name: "Reasoning Effort".to_string(),
                category: Some("thought_level".to_string()),
                kind: "select".to_string(),
                current_value: Some(Value::String(current_effort)),
                options: opts,
            });
        }

        let models = (!available_models.is_empty()).then_some(SessionModelState {
            current_model_id: current_model,
            available_models,
        });
        (models, config_options)
    }

    fn replay_block(&self, sid_str: &str, block: &Value) {
        let Some(kind) = block.get("kind").and_then(Value::as_str) else {
            return;
        };
        match kind {
            "user" => {
                let text = block.get("content").and_then(Value::as_str).unwrap_or("");
                if !text.is_empty() {
                    self.emit_update(
                        sid_str,
                        json!({
                            "sessionUpdate": "user_message_chunk",
                            "content": { "type": "text", "text": text },
                        }),
                    );
                }
            }
            "reasoning" => {
                let text = block.get("content").and_then(Value::as_str).unwrap_or("");
                if !text.is_empty() {
                    self.emit_update(
                        sid_str,
                        json!({
                            "sessionUpdate": "agent_thought_chunk",
                            "content": { "type": "text", "text": text },
                        }),
                    );
                }
            }
            "assistant" => {
                let text = block.get("content").and_then(Value::as_str).unwrap_or("");
                if !text.is_empty() {
                    self.emit_update(
                        sid_str,
                        json!({
                            "sessionUpdate": "agent_message_chunk",
                            "content": { "type": "text", "text": text },
                        }),
                    );
                }
            }
            "tool_request" => {
                let call_id = block
                    .get("call_id")
                    .and_then(Value::as_str)
                    .unwrap_or("call");
                let name = block.get("name").and_then(Value::as_str).unwrap_or("tool");
                let intent = block.get("intent").and_then(Value::as_str).unwrap_or("");
                let title = if intent.is_empty() { name } else { intent };
                let raw_input = block
                    .get("args")
                    .and_then(Value::as_str)
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                    .unwrap_or_else(|| json!({}));
                self.emit_update(
                    sid_str,
                    json!({
                        "sessionUpdate": "tool_call",
                        "toolCallId": call_id,
                        "title": title,
                        "kind": tool_kind_for(name),
                        "status": "in_progress",
                        "rawInput": raw_input,
                        "_meta": { "toolName": name },
                    }),
                );
            }
            "tool_result" => {
                let call_id = block
                    .get("call_id")
                    .and_then(Value::as_str)
                    .unwrap_or("call");
                let ok = is_tool_ok(block.get("ok"));
                let result = block.get("result").and_then(Value::as_str).unwrap_or("");
                let status = if ok { "completed" } else { "failed" };
                let mut update = json!({
                    "sessionUpdate": "tool_call_update",
                    "toolCallId": call_id,
                    "status": status,
                });
                if !result.is_empty() {
                    update["content"] = json!([
                        { "type": "content", "content": { "type": "text", "text": result } }
                    ]);
                }
                if let Some(memo) = block.get("memo").filter(|v| !v.is_null()) {
                    update["_meta"] = json!({ "memo": memo });
                }
                self.emit_update(sid_str, update);
            }
            _ => {}
        }
    }
}

fn parse_session_id(params: &Value) -> Result<i64> {
    let raw = params
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("missing `sessionId`"))?;
    raw.parse::<i64>()
        .map_err(|_| anyhow!("invalid sessionId `{raw}`"))
}

fn collect_missing_ranges(structure: Option<&Value>, have: &HashSet<i64>) -> Vec<[i64; 2]> {
    let Some(turns) = structure.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut missing = Vec::new();
    for turn in turns {
        let Some(ranges) = turn.get("ranges").and_then(Value::as_array) else {
            continue;
        };
        for pair in ranges {
            let Some(arr) = pair.as_array().filter(|a| a.len() == 2) else {
                continue;
            };
            let (Some(lo), Some(hi)) = (arr[0].as_i64(), arr[1].as_i64()) else {
                continue;
            };
            if (lo..=hi).any(|id| !have.contains(&id)) {
                missing.push([lo, hi]);
            }
        }
    }
    missing
}

// Parse `/compact [<blocks>|<chars>k] [focus]` using the same rules as MyPi's native TUI command.
fn parse_compact_command(text: &str) -> Option<(Option<Value>, Option<String>)> {
    let trimmed = text.trim();
    let rest = if trimmed == "/compact" {
        ""
    } else if let Some(after) = trimmed.strip_prefix("/compact")
        && after.starts_with(char::is_whitespace)
    {
        after.trim()
    } else {
        return None;
    };
    if rest.is_empty() {
        return Some((None, None));
    }
    let mut parts = rest.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or("");
    let tail = parts.next().unwrap_or("").trim();
    if let Some(n) = head
        .strip_suffix(['k', 'K'])
        .and_then(|s| s.parse::<u64>().ok())
    {
        let focus = (!tail.is_empty()).then(|| tail.to_string());
        return Some((Some(json!({ "chars": n.saturating_mul(1000) })), focus));
    }
    if let Ok(n) = head.parse::<u64>() {
        let focus = (!tail.is_empty()).then(|| tail.to_string());
        return Some((Some(json!({ "blocks": n })), focus));
    }
    Some((None, Some(rest.to_string())))
}
