// ACP `session/update` notification translator, prompt usage recording, and permission option picker.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::acp::schema::v1::{self, PermissionOption, PromptResult, SessionConfigOption};
use crate::ipc::contract::{Frame, Text};

use super::state::{ActiveTool, ActiveTurn, BridgeState};

pub(super) fn apply_session_update(
    st: &mut BridgeState,
    session_id: i64,
    kind: &str,
    update: &Value,
) {
    let replaying = st
        .sessions
        .get(&session_id)
        .and_then(|s| s.active.as_ref())
        .is_some_and(|a| a.replaying);

    match kind {
        "user_message_chunk" => {
            let chunk = update
                .get("content")
                .map(v1::content_text)
                .unwrap_or_default();
            if replaying {
                let has_output = st
                    .sessions
                    .get(&session_id)
                    .and_then(|s| s.active.as_ref())
                    .is_some_and(|a| {
                        !a.text.is_empty() || !a.thinking.is_empty() || !a.tools.is_empty()
                    });
                if has_output {
                    let _ = st.commit_active_turn(session_id);
                    let tid = st.alloc_turn_id();
                    if let Some(sess) = st.sessions.get_mut(&session_id) {
                        sess.active = Some(ActiveTurn::new(tid, chunk, true));
                    }
                } else if let Some(active) = st
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.active.as_mut())
                {
                    active.user_text.push_str(&chunk);
                }
            }
        }
        "agent_message_chunk" | "compaction_summary_chunk" => {
            let text = update
                .get("content")
                .map(v1::content_text)
                .unwrap_or_default();
            if text.is_empty() {
                return;
            }
            let (turn_id, stream_name) = {
                let Some(active) = st
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.active.as_mut())
                else {
                    return;
                };
                if kind == "compaction_summary_chunk" {
                    active.compact = true;
                }
                active.text.push_str(&text);
                (active.turn_id, active.stream_name())
            };
            if !replaying {
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        stream_name,
                        json!({
                            "session": session_id,
                            "turn": turn_id,
                            "kind": "text",
                            "text": text,
                            "usage": Value::Null,
                        }),
                    ),
                    None,
                    true,
                );
            }
        }
        "compaction_update" => {
            if let Some(active) = st
                .sessions
                .get_mut(&session_id)
                .and_then(|s| s.active.as_mut())
            {
                active.compact = true;
            }
        }
        "agent_thought_chunk" => {
            let text = update
                .get("content")
                .map(v1::content_text)
                .unwrap_or_default();
            if text.is_empty() {
                return;
            }
            let (turn_id, stream_name) = {
                let Some(active) = st
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.active.as_mut())
                else {
                    return;
                };
                active.thinking.push_str(&text);
                (active.turn_id, active.stream_name())
            };
            if !replaying {
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        stream_name,
                        json!({
                            "session": session_id,
                            "turn": turn_id,
                            "kind": "thinking",
                            "text": text,
                            "usage": Value::Null,
                        }),
                    ),
                    None,
                    true,
                );
            }
        }
        "tool_call" => {
            let call_id = update
                .get("toolCallId")
                .and_then(Value::as_str)
                .unwrap_or("call")
                .to_string();
            let (name, args, intent) = normalize_tool_call(update, None);
            let turn_id = {
                let Some(active) = st
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.active.as_mut())
                else {
                    return;
                };
                let idx = active.tools.len();
                active.tools.push(ActiveTool {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                    intent: intent.clone(),
                    output: String::new(),
                    memo: None,
                    ok: None,
                    started_ms: now_ms(),
                });
                active.tool_index.insert(call_id.clone(), idx);
                active.turn_id
            };
            if !replaying {
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        "submit",
                        json!({
                            "session": session_id,
                            "turn": turn_id,
                            "kind": "tool_start",
                            "call_id": call_id,
                            "name": name,
                            "args": args,
                            "intent": intent,
                        }),
                    ),
                    None,
                    true,
                );
            }
        }
        "tool_call_update" => {
            let call_id = update
                .get("toolCallId")
                .and_then(Value::as_str)
                .unwrap_or("call")
                .to_string();
            let status = update.get("status").and_then(Value::as_str);
            let content_chunk = update
                .get("content")
                .and_then(Value::as_array)
                .map(|arr| v1::tool_content_text(arr))
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    update.get("rawOutput").map(|v| {
                        if let Some(s) = v.as_str() {
                            s.to_string()
                        } else {
                            serde_json::to_string_pretty(v).unwrap_or_default()
                        }
                    })
                });
            let outcome = {
                let Some(active) = st
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.active.as_mut())
                else {
                    return;
                };
                let turn_id = active.turn_id;
                let idx = match active.tool_index.get(&call_id).copied() {
                    Some(i) => i,
                    None => {
                        let (name, args, intent) = normalize_tool_call(update, None);
                        let i = active.tools.len();
                        active.tools.push(ActiveTool {
                            call_id: call_id.clone(),
                            name,
                            args,
                            intent,
                            output: String::new(),
                            memo: None,
                            ok: None,
                            started_ms: now_ms(),
                        });
                        active.tool_index.insert(call_id.clone(), i);
                        i
                    }
                };
                let tool = &mut active.tools[idx];
                let mut header_changed = false;
                if update.get("kind").is_some()
                    || update.get("title").is_some()
                    || update.get("rawInput").is_some()
                    || update.get("locations").is_some()
                    || update.get("content").is_some()
                {
                    let (new_name, new_args, new_intent) = normalize_tool_call(update, Some(tool));
                    if new_name != tool.name || new_args != tool.args || new_intent != tool.intent {
                        tool.name = new_name;
                        tool.args = new_args;
                        tool.intent = new_intent;
                        header_changed = true;
                    }
                }
                let updated_header = header_changed
                    .then(|| (tool.name.clone(), tool.args.clone(), tool.intent.clone()));
                if let Some(chunk) = &content_chunk {
                    if !tool.output.is_empty() {
                        tool.output.push('\n');
                    }
                    tool.output.push_str(chunk);
                }
                if let Some(memo_val) = update.get("_meta").and_then(|m| m.get("memo")) {
                    if let Some(s) = memo_val.as_str() {
                        tool.memo = Some(s.to_string());
                    } else if !memo_val.is_null() {
                        tool.memo = serde_json::to_string(memo_val).ok();
                    }
                }
                let finished = match status {
                    Some("completed") => {
                        tool.ok = Some(true);
                        Some((
                            true,
                            tool.output.clone(),
                            tool.memo.clone(),
                            now_ms().saturating_sub(tool.started_ms) as i64,
                        ))
                    }
                    Some("failed") => {
                        tool.ok = Some(false);
                        Some((
                            false,
                            tool.output.clone(),
                            tool.memo.clone(),
                            now_ms().saturating_sub(tool.started_ms) as i64,
                        ))
                    }
                    _ => None,
                };
                (turn_id, updated_header, finished)
            };
            if !replaying {
                let (turn_id, updated_header, finished) = outcome;
                if let Some((name, args, intent)) = updated_header {
                    st.deliver(
                        session_id,
                        Frame::new(
                            "stream",
                            "submit",
                            json!({
                                "session": session_id,
                                "turn": turn_id,
                                "kind": "tool_start",
                                "call_id": call_id,
                                "name": name,
                                "args": args,
                                "intent": intent,
                            }),
                        ),
                        None,
                        true,
                    );
                }
                if let Some((ok, result, memo, duration_ms)) = finished {
                    let ok_items = if ok {
                        json!([{ "ok": true }])
                    } else {
                        json!([{ "ok": false, "error": result }])
                    };
                    st.deliver(
                        session_id,
                        Frame::new(
                            "stream",
                            "submit",
                            json!({
                                "session": session_id,
                                "turn": turn_id,
                                "kind": "tool_end",
                                "call_id": call_id,
                                "ok": ok_items,
                                "result": result,
                                "memo": memo,
                                "duration_ms": duration_ms,
                                "truncated": Value::Null,
                            }),
                        ),
                        None,
                        true,
                    );
                } else if let Some(chunk) = content_chunk {
                    st.deliver(
                        session_id,
                        Frame::new(
                            "stream",
                            "submit",
                            json!({
                                "session": session_id,
                                "turn": turn_id,
                                "kind": "tool_progress",
                                "call_id": call_id,
                                "text": chunk,
                            }),
                        ),
                        None,
                        true,
                    );
                }
            }
        }
        "plan" | "plan_update" => {
            if let Some(entries) = update.get("entries").and_then(Value::as_array) {
                let todos: Vec<Value> = entries
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        json!({
                            "id": (i + 1).to_string(),
                            "content": e.get("content").and_then(Value::as_str).unwrap_or(""),
                            "status": e.get("status").and_then(Value::as_str).unwrap_or("pending"),
                        })
                    })
                    .collect();
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.todo = todos;
                }
            }
        }
        "plan_removed" => {
            if let Some(sess) = st.sessions.get_mut(&session_id) {
                sess.todo.clear();
            }
        }
        "usage_update" => {
            if let Some(sess) = st.sessions.get_mut(&session_id) {
                if let Some(used) = update.get("used").and_then(Value::as_u64) {
                    sess.usage.context_used = Some(used);
                }
                if let Some(size) = update.get("size").and_then(Value::as_u64) {
                    sess.usage.context_size = Some(size);
                }
                if let Some(cost) = update.get("cost")
                    && let Some(amount) = cost.get("amount").and_then(Value::as_f64)
                {
                    match cost.get("currency").and_then(Value::as_str) {
                        Some("CNY") => sess.usage.cny = amount,
                        _ => sess.usage.usd = amount,
                    }
                }
            }
        }
        "session_info_update" => {
            if let Some(title) = update.get("title").and_then(Value::as_str) {
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.name = Some(title.to_string());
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
            }
        }
        "config_option_update" => {
            if let Some(raw) = update.get("configOptions")
                && let Ok(opts) = serde_json::from_value::<Vec<SessionConfigOption>>(raw.clone())
            {
                st.update_catalog_from_session(None, &opts);
                if let Some(sess) = st.sessions.get_mut(&session_id) {
                    sess.config_options = opts;
                    sess.sync_from_config_options();
                }
            }
        }
        "notice" => {
            let msg = update
                .get("message")
                .or_else(|| update.get("text"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if !msg.is_empty() && !replaying {
                st.deliver(
                    session_id,
                    Frame::new(
                        "stream",
                        "notice",
                        json!({ "session": session_id, "text": Text::upstream(msg) }),
                    ),
                    None,
                    true,
                );
            }
        }
        _ => {}
    }
}

pub(super) fn record_prompt_usage(st: &mut BridgeState, session_id: i64, pr: &PromptResult) {
    let Some(sess) = st.sessions.get_mut(&session_id) else {
        return;
    };
    let src = pr.usage.as_ref().or_else(|| {
        pr.meta
            .as_ref()
            .and_then(|m| m.get("antigravity"))
            .and_then(|a| a.get("turnUsage"))
    });
    if let Some(u) = src {
        let inp = u
            .get("inputTokens")
            .or_else(|| u.get("promptTokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let out = u
            .get("outputTokens")
            .or_else(|| u.get("completionTokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        sess.usage.prompt_tokens += inp;
        sess.usage.completion_tokens += out;
        sess.usage.cached_tokens += u
            .get("cachedReadTokens")
            .or_else(|| u.get("cachedTokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        sess.usage.cache_write_tokens += u
            .get("cachedWriteTokens")
            .or_else(|| u.get("cacheWriteTokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if sess.usage.context_used.is_none() && (inp > 0 || out > 0) {
            sess.usage.context_used = Some((inp + out) as u64);
        }
    }
}

pub(super) fn pick_permission_outcome(options: &[PermissionOption], decision: &str) -> Value {
    let want_kinds: &[&str] = match decision {
        "allow_session" | "allow_pattern" | "allow_project" => &["allow_always", "allow_once"],
        "allow" => &["allow_once", "allow_always"],
        "deny_session" | "deny_project" => &["reject_always", "reject_once"],
        _ => &["reject_once", "reject_always"],
    };
    for want in want_kinds {
        if let Some(opt) = options.iter().find(|o| o.kind == *want) {
            return json!({ "outcome": { "outcome": "selected", "optionId": opt.option_id } });
        }
    }
    json!({ "outcome": { "outcome": "cancelled" } })
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

// Map standard ACP ToolKind + rawInput/locations/diff into MyPi's native tool card names and args.
fn normalize_tool_call(update: &Value, prev: Option<&ActiveTool>) -> (String, String, String) {
    let raw_kind = update.get("kind").and_then(Value::as_str);
    let intent = update
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| prev.map(|p| p.intent.clone()))
        .unwrap_or_default();

    let raw_input = update.get("rawInput");
    let loc_path = update
        .get("locations")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|loc| loc.get("path"))
        .and_then(Value::as_str);

    let meta_tool_name = update
        .get("_meta")
        .and_then(|m| m.get("toolName"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());

    let name = if let Some(exact) = meta_tool_name {
        exact.to_string()
    } else {
        match raw_kind {
            Some("execute") => "shell".to_string(),
            Some("edit") => "edit".to_string(),
            Some("search") => {
                let is_local = loc_path.is_some()
                    || raw_input.and_then(Value::as_object).is_some_and(|m| {
                        [
                            "path",
                            "Path",
                            "root",
                            "directory",
                            "SearchPath",
                            "SearchDirectory",
                            "glob",
                            "pattern",
                            "Pattern",
                            "regex",
                            "include",
                        ]
                        .iter()
                        .any(|k| m.contains_key(*k))
                    });
                if is_local { "grep" } else { "search" }.to_string()
            }
            Some("read") => "read".to_string(),
            Some("fetch") => "browser".to_string(),
            Some(other) if !other.is_empty() => other.to_string(),
            _ => prev
                .map(|p| p.name.clone())
                .filter(|n| !n.is_empty() && n != "tool")
                .unwrap_or_else(|| "tool".to_string()),
        }
    };

    let diff_item = update
        .get("content")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .find(|c| c.get("type").and_then(Value::as_str) == Some("diff"))
        });

    let mut obj = prev
        .and_then(|p| serde_json::from_str::<serde_json::Map<String, Value>>(&p.args).ok())
        .unwrap_or_default();
    if let Some(map) = raw_input.and_then(Value::as_object) {
        for (k, v) in map {
            obj.insert(k.clone(), v.clone());
        }
    }

    match name.as_str() {
        "shell" => {
            let cmd = first_str(&obj, &["command", "CommandLine", "cmd"])
                .or_else(|| (!intent.is_empty()).then_some(intent.as_str()));
            if let Some(cmd) = cmd {
                obj.insert("command".to_string(), json!(cmd));
            }
        }
        "edit" => {
            let path = diff_item
                .and_then(|d| d.get("path").and_then(Value::as_str))
                .or(loc_path)
                .or_else(|| first_str(&obj, &["path", "Path", "file_path", "TargetFile"]));
            if let Some(path) = path {
                obj.insert("path".to_string(), json!(path));
            }
            if let Some(d) = diff_item {
                if let Some(old) = d.get("oldText").and_then(Value::as_str) {
                    obj.insert("old".to_string(), json!(old));
                }
                if let Some(new) = d.get("newText").and_then(Value::as_str) {
                    obj.insert("new".to_string(), json!(new));
                }
            }
        }
        "grep" | "search" => {
            let query = first_str(&obj, &["query", "Query", "pattern", "Pattern"])
                .or_else(|| (!intent.is_empty()).then_some(intent.as_str()));
            if let Some(query) = query {
                obj.insert("query".to_string(), json!(query));
            }
        }
        "read" => {
            let path = loc_path
                .or_else(|| first_str(&obj, &["path", "Path", "file_path", "AbsolutePath"]));
            if let Some(path) = path {
                obj.insert("path".to_string(), json!(path));
            }
        }
        _ => {}
    }

    let args = Value::Object(obj).to_string();
    (name, args, intent)
}

fn first_str<'a>(map: &'a serde_json::Map<String, Value>, keys: &[&str]) -> Option<&'a str> {
    for &k in keys {
        if let Some(s) = map.get(k).and_then(Value::as_str)
            && !s.is_empty()
        {
            return Some(s);
        }
    }
    None
}
