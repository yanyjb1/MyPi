// MyPi `call` and `post` RPC handlers translated into standard ACP v1 requests.

use serde_json::{Value, json};

use crate::acp::schema::v1::{
    CancelParams, ListSessionsParams, ListSessionsResult, LoadSessionParams, NewSessionParams,
    NewSessionResult, SetConfigOptionParams, SetConfigOptionResult, SetTitleParams, methods,
};
use crate::ipc::contract::Frame;
use crate::platform::time;

use super::events::pick_permission_outcome;
use super::state::{ACP_PROVIDER, AcpSession, ActiveTurn};
use super::translate::{AcpBridge, opt_str, parse_ranges, req_i64, req_str};

const LATEST_BLOCKS: usize = 32;

impl AcpBridge {
    pub(super) fn handle_call(&self, frame: &Frame) -> Result<Value, String> {
        let ask = &frame.payload;
        match frame.name.as_str() {
            "config" => self.call_config(req_str(ask, "key")?),
            "pools" => Ok(self.call_pools()),
            "sessions" => self.call_sessions(opt_str(ask, "under")),
            "init" => self.call_init(req_i64(ask, "session")?),
            "blocks" => self.call_blocks(req_i64(ask, "session")?, parse_ranges(ask)?),
            "meta" => self.call_meta(req_i64(ask, "session")?),
            "usage" => self.call_usage(req_i64(ask, "session")?),
            "todo" => self.call_todo(req_i64(ask, "session")?),
            "children" => Ok(json!({ "rows": [] })),
            "memo" => Ok(json!({ "items": [] })),
            other => Err(format!("unsupported ACP call `{other}`")),
        }
    }

    pub(super) fn handle_post(
        self: &std::sync::Arc<Self>,
        conn_id: u64,
        frame: &Frame,
    ) -> Result<Value, String> {
        let ask = &frame.payload;
        match frame.name.as_str() {
            "init" => self.post_init(ask),
            "meta" => self.post_meta(ask),
            "interrupt" => self.post_interrupt(req_i64(ask, "session")?),
            "audit" => self.post_audit(ask),
            "delete" => self.post_delete(req_i64(ask, "session")?),
            "mailbox" => self.post_mailbox(conn_id, ask),
            "default_model" | "memo" => Ok(json!({})),
            other => Err(format!("unsupported ACP post `{other}`")),
        }
    }

    fn call_config(&self, key: &str) -> Result<Value, String> {
        if key == "config.server.api.defaultModel" {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let addr = format!("{ACP_PROVIDER}:{}", st.default_model_id);
            return Ok(json!({ "key": key, "value": addr }));
        }
        if let Some(addr) = key.strip_prefix("models.model.") {
            let model_id = addr
                .strip_prefix(&format!("{ACP_PROVIDER}:"))
                .unwrap_or(addr);
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let found = st.available_models.iter().find(|m| m.model_id == model_id);
            let name = found.map(|m| m.name.as_str()).unwrap_or(model_id);
            let context_window = st
                .sessions
                .values()
                .find(|s| s.model_id == model_id && s.usage.context_size.is_some())
                .and_then(|s| s.usage.context_size)
                .unwrap_or(200000);
            let entry = json!({
                "provider": ACP_PROVIDER,
                "address": format!("{ACP_PROVIDER}:{model_id}"),
                "id": model_id,
                "name": name,
                "contextWindow": context_window,
                "maxOutputTokens": 65536,
                "vision": true,
                "reasoningEfforts": st.default_efforts,
                "currency": "USD",
                "cost": { "input": 0.0, "output": 0.0, "cacheRead": 0.0, "cacheWrite": 0.0 },
            });
            return Ok(json!({ "key": key, "value": entry }));
        }
        let val = self
            .cfg
            .get_json(key)
            .map_err(|_| format!("unknown config key `{key}`"))?;
        Ok(json!({ "key": key, "value": val }))
    }

    fn call_pools(&self) -> Value {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let models: Vec<Value> = st
            .available_models
            .iter()
            .map(|m| {
                json!({
                    "provider": ACP_PROVIDER,
                    "id": m.model_id,
                    "address": format!("{ACP_PROVIDER}:{}", m.model_id),
                    "name": m.name,
                    "context_window": 200000,
                    "max_output_tokens": 65536,
                    "currency": "USD",
                })
            })
            .collect();
        json!({ "models": models, "profiles": [], "skills": [] })
    }

    fn call_sessions(&self, under: Option<&str>) -> Result<Value, String> {
        let can_list = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .capabilities
            .session_capabilities
            .list
            .is_some();

        if can_list {
            let params = ListSessionsParams {
                cwd: under.map(str::to_string),
                cursor: None,
            };
            if let Ok(raw) = self
                .wire
                .call(methods::SESSION_LIST, serde_json::to_value(params).unwrap())
                && let Ok(listed) = serde_json::from_value::<ListSessionsResult>(raw)
            {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                for info in listed.sessions {
                    if let Some(&id) = st.acp_to_id.get(&info.session_id) {
                        if let Some(sess) = st.sessions.get_mut(&id) {
                            if info.title.is_some() {
                                sess.name = info.title;
                            }
                            if info.updated_at.is_some() {
                                sess.updated_at = info.updated_at;
                            }
                        }
                    } else {
                        let id = st.alloc_session_id();
                        let started = info.updated_at.clone().unwrap_or_else(time::now_stamp);
                        let model_id = st.default_model_id.clone();
                        st.acp_to_id.insert(info.session_id.clone(), id);
                        st.sessions.insert(
                            id,
                            AcpSession {
                                id,
                                acp_id: info.session_id,
                                cwd: info.cwd,
                                name: info.title,
                                started_at: started,
                                updated_at: info.updated_at,
                                model_id,
                                effort: None,
                                mode_id: None,
                                config_options: Vec::new(),
                                turns: Vec::new(),
                                blocks: Default::default(),
                                todo: Vec::new(),
                                usage: Default::default(),
                                active: None,
                                mailbox: None,
                                loaded: false,
                            },
                        );
                    }
                }
            }
        }

        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut rows: Vec<(String, i64, Value)> = st
            .sessions
            .values()
            .filter(|s| under.is_none_or(|dir| s.cwd == dir))
            .map(|s| {
                let ts = s.updated_at.clone().unwrap_or_else(|| s.started_at.clone());
                let mut row = s.meta_json();
                if let Value::Object(map) = &mut row {
                    map.insert("active_session".to_string(), json!(s.id));
                    map.insert("branches".to_string(), json!(1));
                    map.insert("last_ts".to_string(), json!(ts));
                    map.insert("rounds".to_string(), json!(s.turns.len() as i64));
                    map.insert("bytes".to_string(), json!(0));
                    map.insert(
                        "first_user".to_string(),
                        s.name.clone().map(Value::String).unwrap_or(Value::Null),
                    );
                }
                (ts, s.id, row)
            })
            .collect();
        rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        let rows: Vec<Value> = rows.into_iter().map(|(_, _, r)| r).collect();
        Ok(json!({ "rows": rows }))
    }

    fn call_init(&self, session_id: i64) -> Result<Value, String> {
        let need_load = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let sess = st
                .sessions
                .get(&session_id)
                .ok_or_else(|| format!("unknown session {session_id}"))?;
            if !sess.loaded && st.capabilities.load_session {
                Some((sess.acp_id.clone(), sess.cwd.clone()))
            } else {
                None
            }
        };

        if let Some((acp_id, cwd)) = need_load {
            {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let tid = st.alloc_turn_id();
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.active = Some(ActiveTurn::new(tid, String::new(), true));
                }
            }
            let params = LoadSessionParams {
                session_id: acp_id,
                cwd,
                mcp_servers: Vec::new(),
            };
            let res = self
                .wire
                .call(methods::SESSION_LOAD, serde_json::to_value(params).unwrap());
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let _ = st.commit_active_turn(session_id);
            if let Ok(raw) = res
                && let Ok(loaded) = serde_json::from_value::<NewSessionResult>(raw)
            {
                st.update_catalog_from_session(loaded.models.as_ref(), &loaded.config_options);
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    if !loaded.config_options.is_empty() {
                        sess.config_options = loaded.config_options;
                        sess.sync_from_config_options();
                    }
                    sess.loaded = true;
                }
            } else if let Some(sess) = st.sessions.get_mut(&session_id) {
                sess.loaded = true;
            }
        }

        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let sess = st
            .sessions
            .get(&session_id)
            .ok_or_else(|| format!("unknown session {session_id}"))?;
        let todo = if sess.todo.is_empty() {
            Value::Null
        } else {
            Value::Array(sess.todo.clone())
        };
        Ok(json!({
            "session": session_id,
            "structure": sess.structure_json(),
            "blocks": sess.latest_blocks(LATEST_BLOCKS),
            "branches": [],
            "todo": todo,
            "effort": sess.effort,
        }))
    }

    fn call_blocks(&self, session_id: i64, ranges: Vec<[i64; 2]>) -> Result<Value, String> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let sess = st
            .sessions
            .get(&session_id)
            .ok_or_else(|| format!("unknown session {session_id}"))?;
        Ok(json!({
            "session": session_id,
            "blocks": sess.blocks_in_ranges(&ranges),
        }))
    }

    fn call_meta(&self, session_id: i64) -> Result<Value, String> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.sessions
            .get(&session_id)
            .map(AcpSession::meta_json)
            .ok_or_else(|| format!("unknown session {session_id}"))
    }

    fn call_usage(&self, session_id: i64) -> Result<Value, String> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let sess = st
            .sessions
            .get(&session_id)
            .ok_or_else(|| format!("unknown session {session_id}"))?;
        let u = &sess.usage;
        let total = u.prompt_tokens + u.completion_tokens;
        let hit_rate = if total > 0 {
            u.cached_tokens as f64 / total as f64
        } else {
            0.0
        };
        let fx = self
            .cfg
            .get_json("config.ui.tui.fx.usdCny")
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|&r| r > 0.0)
            .unwrap_or(6.0);
        let (usd, cny) = if u.usd > 0.0 && u.cny == 0.0 {
            (u.usd, u.usd * fx)
        } else if u.cny > 0.0 && u.usd == 0.0 {
            (u.cny / fx, u.cny)
        } else {
            (u.usd, u.cny)
        };
        Ok(json!({
            "prompt_tokens": u.prompt_tokens,
            "completion_tokens": u.completion_tokens,
            "cached_tokens": u.cached_tokens,
            "cache_write_tokens": u.cache_write_tokens,
            "total_tokens": total,
            "cache_hit_rate": hit_rate,
            "cny": cny,
            "usd": usd,
            "context": u.context_used,
            "estimated": false,
            "baseline_prompt": Value::Null,
            "groups": [],
            "subagent_price": Value::Null,
            "subagent_groups": [],
        }))
    }

    fn call_todo(&self, session_id: i64) -> Result<Value, String> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let sess = st
            .sessions
            .get(&session_id)
            .ok_or_else(|| format!("unknown session {session_id}"))?;
        Ok(Value::Array(sess.todo.clone()))
    }

    fn post_init(&self, ask: &Value) -> Result<Value, String> {
        let cwd = req_str(ask, "cwd")?.to_string();
        let name = opt_str(ask, "name").map(str::to_string);
        let reused = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match st.warm_session.as_ref() {
                Some((warm_cwd, _)) if warm_cwd == &cwd => st.warm_session.take().map(|(_, r)| r),
                _ => None,
            }
        };
        let created = match reused {
            Some(r) => r,
            None => {
                let params = NewSessionParams {
                    cwd: cwd.clone(),
                    mcp_servers: Vec::new(),
                };
                let raw = self
                    .wire
                    .call(methods::SESSION_NEW, serde_json::to_value(params).unwrap())
                    .map_err(|e| format!("{e:#}"))?;
                serde_json::from_value::<NewSessionResult>(raw)
                    .map_err(|e| format!("invalid session/new result: {e}"))?
            }
        };

        let (session_id, acp_id) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.update_catalog_from_session(created.models.as_ref(), &created.config_options);
            let id = st.alloc_session_id();
            let model_id = created
                .models
                .as_ref()
                .map(|m| m.current_model_id.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| st.default_model_id.clone());
            let mode_id = created
                .modes
                .as_ref()
                .map(|m| m.current_mode_id.clone())
                .filter(|m| !m.is_empty());
            let mut sess = AcpSession {
                id,
                acp_id: created.session_id.clone(),
                cwd,
                name,
                started_at: time::now_stamp(),
                updated_at: None,
                model_id,
                effort: None,
                mode_id,
                config_options: created.config_options,
                turns: Vec::new(),
                blocks: Default::default(),
                todo: Vec::new(),
                usage: Default::default(),
                active: None,
                mailbox: None,
                loaded: true,
            };
            sess.sync_from_config_options();
            st.acp_to_id.insert(created.session_id.clone(), id);
            st.sessions.insert(id, sess);
            (id, created.session_id)
        };

        if let Some(target) = ask.get("model").and_then(extract_model_id) {
            let _ = self.apply_config_option(session_id, &acp_id, "model", &target);
        }
        if let Some(effort_raw) = opt_str(ask, "effort")
            && effort_raw != "auto"
        {
            let _ = self.apply_config_option(session_id, &acp_id, "thought_level", effort_raw);
        }

        Ok(json!({ "session": session_id }))
    }

    fn post_meta(&self, ask: &Value) -> Result<Value, String> {
        let name = req_str(ask, "name")?;
        let content = ask
            .get("content")
            .ok_or_else(|| "missing `content`".to_string())?;
        let session_id = req_i64(content, "session")?;
        let acp_id = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sessions
            .get(&session_id)
            .map(|s| s.acp_id.clone())
            .ok_or_else(|| format!("unknown session {session_id}"))?;

        match name {
            "switch" => {
                let model_id = content
                    .get("model")
                    .and_then(extract_model_id)
                    .ok_or_else(|| "missing `model`".to_string())?;
                self.apply_config_option(session_id, &acp_id, "model", &model_id)?;
                let address = format!("{ACP_PROVIDER}:{model_id}");
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.model_id = model_id;
                }
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        "signal",
                        json!({ "signal": "model", "model": address }),
                    ),
                    None,
                    false,
                );
                Ok(json!({ "model": address }))
            }
            "effort" => {
                let effort = req_str(content, "effort")?;
                self.apply_config_option(session_id, &acp_id, "thought_level", effort)?;
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.effort = Some(effort.to_string());
                }
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        "signal",
                        json!({ "signal": "effort", "effort": effort }),
                    ),
                    None,
                    false,
                );
                Ok(json!({ "effort": effort }))
            }
            "name" => {
                let title = opt_str(content, "name").map(str::to_string);
                let _ = self.wire.call(
                    methods::SESSION_SET_TITLE,
                    serde_json::to_value(SetTitleParams {
                        session_id: acp_id,
                        title: title.clone(),
                    })
                    .unwrap(),
                );
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.name = title.clone();
                }
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        "signal",
                        json!({ "signal": "name", "name": title }),
                    ),
                    None,
                    false,
                );
                Ok(json!({ "name": title }))
            }
            "cwd" => {
                let path = req_str(content, "path")?.to_string();
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.cwd = path.clone();
                }
                st.deliver(
                    session_id,
                    Frame::new("stream", "signal", json!({ "signal": "cwd", "cwd": path })),
                    None,
                    false,
                );
                Ok(json!({ "cwd": path }))
            }
            "rewind" => Err("rewind is not supported by ACP v1 agents".to_string()),
            other => Err(format!("unknown meta field `{other}`")),
        }
    }

    fn apply_config_option(
        &self,
        session_id: i64,
        acp_id: &str,
        category: &str,
        value: &str,
    ) -> Result<(), String> {
        let config_id = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sessions
            .get(&session_id)
            .and_then(|s| s.config_id_for(category))
            .unwrap_or_else(|| category.to_string());
        let params = SetConfigOptionParams {
            session_id: acp_id.to_string(),
            config_id,
            value: Value::String(value.to_string()),
        };
        let raw = self
            .wire
            .call(
                methods::SESSION_SET_CONFIG_OPTION,
                serde_json::to_value(params).unwrap(),
            )
            .map_err(|e| format!("{e:#}"))?;
        if let Ok(res) = serde_json::from_value::<SetConfigOptionResult>(raw)
            && !res.config_options.is_empty()
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.update_catalog_from_session(None, &res.config_options);
            if let Some(sess) = st.sessions.get_mut(&session_id) {
                sess.config_options = res.config_options;
                sess.sync_from_config_options();
            }
        }
        Ok(())
    }

    fn post_interrupt(&self, session_id: i64) -> Result<Value, String> {
        let acp_id = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sessions
            .get(&session_id)
            .map(|s| s.acp_id.clone())
            .ok_or_else(|| format!("unknown session {session_id}"))?;
        let _ = self.wire.notify(
            methods::SESSION_CANCEL,
            serde_json::to_value(CancelParams { session_id: acp_id }).unwrap(),
        );
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let ids: Vec<String> = st
            .permissions
            .iter()
            .filter(|(_, p)| p.session == session_id)
            .map(|(k, _)| k.clone())
            .collect();
        for id in ids {
            if let Some(p) = st.permissions.remove(&id) {
                let _ = p
                    .reply_tx
                    .send(json!({ "outcome": { "outcome": "cancelled" } }));
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        "signal",
                        json!({ "signal": "audit_done", "id": id }),
                    ),
                    None,
                    true,
                );
            }
        }
        Ok(json!({}))
    }

    fn post_audit(&self, ask: &Value) -> Result<Value, String> {
        let session_id = req_i64(ask, "session")?;
        let id = req_str(ask, "id")?;
        let decision = req_str(ask, "decision")?;
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pending) = st.permissions.remove(id) {
            let reply = pick_permission_outcome(&pending.options, decision);
            let _ = pending.reply_tx.send(reply);
            st.deliver(
                session_id,
                Frame::new(
                    "stream",
                    "signal",
                    json!({ "signal": "audit_done", "id": id }),
                ),
                None,
                true,
            );
        }
        Ok(json!({}))
    }

    fn post_delete(&self, session_id: i64) -> Result<Value, String> {
        let (acp_id, can_delete, can_close) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let Some(sess) = st.sessions.remove(&session_id) else {
                return Ok(json!({}));
            };
            st.acp_to_id.remove(&sess.acp_id);
            st.buffers.remove(&session_id);
            (
                sess.acp_id,
                st.capabilities.session_capabilities.delete.is_some(),
                st.capabilities.session_capabilities.close.is_some(),
            )
        };
        if can_delete {
            let _ = self
                .wire
                .call(methods::SESSION_DELETE, json!({ "sessionId": acp_id }));
        } else if can_close {
            let _ = self
                .wire
                .call(methods::SESSION_CLOSE, json!({ "sessionId": acp_id }));
        }
        Ok(json!({}))
    }

    fn post_mailbox(self: &std::sync::Arc<Self>, conn_id: u64, ask: &Value) -> Result<Value, String> {
        let session_id = req_i64(ask, "session")?;
        let text = opt_str(ask, "text").unwrap_or("").to_string();
        let immediate = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let viewer = st.conns.get(&conn_id).and_then(|e| e.viewer.clone());
            if let Some(entry) = st.conns.get_mut(&conn_id) {
                entry.session = Some(session_id);
            }
            if text.trim().is_empty() {
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.mailbox = None;
                }
                None
            } else {
                let busy = st
                    .sessions
                    .get(&session_id)
                    .ok_or_else(|| format!("unknown session {session_id}"))?
                    .active
                    .is_some();
                if busy {
                    if let Some(sess) = st.sessions.get_mut(&session_id) {
                        sess.mailbox = Some((text, viewer));
                    }
                    None
                } else {
                    let turn_id = st.alloc_turn_id();
                    let acp_id = {
                        let sess = st
                            .sessions
                            .get_mut(&session_id)
                            .ok_or_else(|| format!("unknown session {session_id}"))?;
                        sess.active = Some(ActiveTurn::new(turn_id, text.clone(), false));
                        sess.acp_id.clone()
                    };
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
                    Some((acp_id, text))
                }
            }
        };
        if let Some((acp_id, prompt_text)) = immediate {
            self.spawn_prompt_loop(session_id, acp_id, prompt_text)?;
        }
        Ok(json!({}))
    }
}

// Extract the model id from MyPi's `{"provider", "model"}` payload object.
fn extract_model_id(val: &Value) -> Option<String> {
    val.get("model").and_then(Value::as_str).map(str::to_string)
}
