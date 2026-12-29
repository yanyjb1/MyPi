// Translate MyPi IPC stream frames into ACP v1 `session/update` notifications and permission requests.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::acp::schema::v1::{methods, tool_kind_for};
use crate::ipc::contract::Frame;

use super::bridge::ServerBridge;
use super::state::PromptOutcome;

impl ServerBridge {
    pub(super) fn on_stream(self: &Arc<Self>, frame: Frame) {
        match frame.name.as_str() {
            "submit" | "compact" | "mailbox" | "wake" => self.on_turn_frame(&frame.payload),
            "notice" => self.on_notice(&frame.payload),
            "signal" => self.on_signal(&frame.payload),
            _ => {}
        }
    }

    fn on_turn_frame(&self, payload: &Value) {
        let Some(session_id) = payload.get("session").and_then(Value::as_i64) else {
            return;
        };
        let sid_str = session_id.to_string();

        // Structure completion frame ends the active prompt turn.
        if payload
            .get("closed")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(active) = st.active.remove(&session_id) {
                let stop_reason = if active.cancelled {
                    "cancelled"
                } else {
                    "end_turn"
                };
                let _ = active.done_tx.send(PromptOutcome {
                    stop_reason: stop_reason.to_string(),
                    usage: active.usage.to_acp_value(),
                });
            }
            return;
        }

        let Some(kind) = payload.get("kind").and_then(Value::as_str) else {
            return;
        };

        if let Some(usage) = payload.get("usage")
            && !usage.is_null()
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(active) = st.active.get_mut(&session_id) {
                active.usage.record(usage);
            }
        }

        match kind {
            "text" => {
                let text = payload.get("text").and_then(Value::as_str).unwrap_or("");
                if !text.is_empty() {
                    let compaction_id = self
                        .state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .active
                        .get(&session_id)
                        .and_then(|a| a.compaction_id.clone());
                    if let Some(cid) = compaction_id {
                        self.emit_update(
                            &sid_str,
                            json!({
                                "sessionUpdate": "compaction_summary_chunk",
                                "compactionId": cid,
                                "content": { "type": "text", "text": text },
                            }),
                        );
                    } else {
                        self.emit_update(
                            &sid_str,
                            json!({
                                "sessionUpdate": "agent_message_chunk",
                                "content": { "type": "text", "text": text },
                            }),
                        );
                    }
                }
            }
            "thinking" => {
                let text = payload.get("text").and_then(Value::as_str).unwrap_or("");
                if !text.is_empty() {
                    self.emit_update(
                        &sid_str,
                        json!({
                            "sessionUpdate": "agent_thought_chunk",
                            "content": { "type": "text", "text": text },
                        }),
                    );
                }
            }
            "tool_start" => {
                let call_id = payload
                    .get("call_id")
                    .and_then(Value::as_str)
                    .unwrap_or("call");
                let name = payload.get("name").and_then(Value::as_str).unwrap_or("tool");
                let intent = payload.get("intent").and_then(Value::as_str).unwrap_or("");
                let title = if intent.is_empty() { name } else { intent };
                let raw_input = payload
                    .get("args")
                    .and_then(Value::as_str)
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                    .unwrap_or_else(|| json!({}));
                self.emit_update(
                    &sid_str,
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
            "tool_progress" => {
                let call_id = payload
                    .get("call_id")
                    .and_then(Value::as_str)
                    .unwrap_or("call");
                let text = payload.get("text").and_then(Value::as_str).unwrap_or("");
                if !text.is_empty() {
                    self.emit_update(
                        &sid_str,
                        json!({
                            "sessionUpdate": "tool_call_update",
                            "toolCallId": call_id,
                            "status": "in_progress",
                            "content": [{ "type": "content", "content": { "type": "text", "text": text } }],
                        }),
                    );
                }
            }
            "tool_end" => {
                let call_id = payload
                    .get("call_id")
                    .and_then(Value::as_str)
                    .unwrap_or("call");
                let ok = is_tool_ok(payload.get("ok"));
                let result = payload.get("result").and_then(Value::as_str).unwrap_or("");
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
                    update["rawOutput"] = Value::String(result.to_string());
                }
                if let Some(memo) = payload.get("memo").filter(|v| !v.is_null()) {
                    update["_meta"] = json!({ "memo": memo });
                }
                self.emit_update(&sid_str, update);
            }
            _ => {}
        }
    }

    fn on_notice(&self, payload: &Value) {
        let Some(session_id) = payload.get("session").and_then(Value::as_i64) else {
            return;
        };
        let msg = extract_notice_text(payload.get("text"));
        if !msg.is_empty() {
            self.emit_update(
                &session_id.to_string(),
                json!({ "sessionUpdate": "notice", "message": msg }),
            );
        }
    }

    fn on_signal(self: &Arc<Self>, payload: &Value) {
        let Some(signal) = payload.get("signal").and_then(Value::as_str) else {
            return;
        };
        let session_id = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.watched
        };
        let Some(session_id) = session_id else {
            return;
        };
        match signal {
            "audit" => {
                let audit_id = payload
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if audit_id.is_empty() {
                    return;
                }
                let tool = payload
                    .get("tool")
                    .and_then(Value::as_str)
                    .unwrap_or("tool")
                    .to_string();
                let detail = payload
                    .get("detail")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let me = Arc::clone(self);
                let _ = std::thread::Builder::new()
                    .name(format!("acp-srv-audit-{audit_id}"))
                    .spawn(move || me.forward_audit(session_id, audit_id, tool, detail));
            }
            "name" => {
                if let Some(title) = payload.get("name").and_then(Value::as_str) {
                    self.emit_update(
                        &session_id.to_string(),
                        json!({
                            "sessionUpdate": "session_info_update",
                            "title": title,
                        }),
                    );
                }
            }
            _ => {}
        }
    }

    fn forward_audit(&self, session_id: i64, audit_id: String, tool: String, detail: String) {
        let raw_input = serde_json::from_str::<Value>(&detail)
            .unwrap_or_else(|_| Value::String(detail));
        let params = json!({
            "sessionId": session_id.to_string(),
            "toolCall": {
                "toolCallId": audit_id,
                "title": tool,
                "kind": tool_kind_for(&tool),
                "rawInput": raw_input,
            },
            "options": [
                { "optionId": "allow_once", "name": "Allow once", "kind": "allow_once" },
                { "optionId": "allow_always", "name": "Allow for session", "kind": "allow_always" },
                { "optionId": "reject_once", "name": "Deny once", "kind": "reject_once" },
                { "optionId": "reject_always", "name": "Deny for session", "kind": "reject_always" },
            ],
        });
        let decision = match self.wire.call(methods::SESSION_REQUEST_PERMISSION, params) {
            Ok(resp) => map_permission_response(&resp),
            Err(_) => "deny",
        };
        let _ = self.ipc.post(
            "audit",
            json!({
                "session": session_id,
                "id": audit_id,
                "decision": decision,
            }),
        );
    }

    pub(super) fn emit_update(&self, session_id: &str, update: Value) {
        let _ = self.wire.notify(
            methods::SESSION_UPDATE,
            json!({
                "sessionId": session_id,
                "update": update,
            }),
        );
    }
}

pub(super) fn is_tool_ok(ok_field: Option<&Value>) -> bool {
    let Some(arr) = ok_field.and_then(Value::as_array) else {
        return true;
    };
    if arr.is_empty() {
        return true;
    }
    arr.iter()
        .all(|item| item.get("ok").and_then(Value::as_bool).unwrap_or(true))
}

fn map_permission_response(resp: &Value) -> &'static str {
    let outcome = resp.get("outcome").unwrap_or(resp);
    if outcome.get("outcome").and_then(Value::as_str) != Some("selected") {
        return "deny";
    }
    match outcome.get("optionId").and_then(Value::as_str) {
        Some("allow_once") => "allow",
        Some("allow_always") => "allow_session",
        Some("reject_always") => "deny_session",
        _ => "deny",
    }
}

fn extract_notice_text(val: Option<&Value>) -> String {
    let Some(v) = val else {
        return String::new();
    };
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(s) = v.get("text").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(k) = v.get("key").and_then(Value::as_str) {
        return k.to_string();
    }
    String::new()
}
