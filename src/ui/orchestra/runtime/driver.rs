// Short-lived IPC session driver: open on demand, run one turn (or probe+rewind), disconnect.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;
use crate::ui::session::Session;

use super::super::spec::RoleSpec;

#[derive(Debug, Clone)]
pub(crate) struct TurnResult {
    pub reply: String,
    pub turn: i64,
    pub first_block: Option<i64>,
}

#[derive(Debug, Clone)]
pub(crate) struct ProbeResult {
    pub answer: String,
    pub fork_session: i64,
    pub next_main_session: i64,
}

// Create one role's backing session on the server and disconnect immediately.
pub(crate) fn create_session(
    endpoint: Endpoint,
    cwd: &Path,
    session_name: &str,
    role_name: &str,
    role: &RoleSpec,
    card_text: &str,
) -> Result<i64> {
    let session = Session::open(endpoint, None)?;
    let mut payload = Map::new();
    payload.insert("cwd".to_string(), json!(cwd.to_string_lossy()));
    payload.insert("name".to_string(), json!(session_name));
    if let Some(profile) = &role.profile {
        payload.insert("profile".to_string(), json!(profile));
    }
    if let Some(model) = &role.model {
        let (provider, model_id) = model
            .split_once(':')
            .with_context(|| format!("invalid model `{model}` for role `{role_name}`"))?;
        payload.insert(
            "model".to_string(),
            json!({ "provider": provider, "model": model_id }),
        );
    }
    payload.insert(
        "vars".to_string(),
        json!({
            "name": role_name,
            "card": card_text,
        }),
    );

    if !session.send(Frame::new("post", "init", Value::Object(payload))) {
        session.hang_up();
        bail!("failed to send `post/init` for role `{role_name}`");
    }

    let reply = wait_reply(&session, "post", "init")
        .with_context(|| format!("creating session for role `{role_name}`"))?;
    disconnect(&session);

    reply["session"]
        .as_i64()
        .with_context(|| format!("`post/init` reply missing session id: {reply}"))
}

// Resume an existing session, submit one user message, collect assistant text, and disconnect.
pub(crate) fn run_turn(endpoint: Endpoint, session_id: i64, text: &str) -> Result<TurnResult> {
    let session = Session::open(endpoint, Some(session_id))?;
    let res = drive_turn(&session, session_id, text);
    disconnect(&session);
    res
}

// Ask one probe question on the current main session, then rewind so the probe stays on the
// original session as a preserved fork while the returned session becomes the clean main line.
pub(crate) fn probe_turn(
    endpoint: Endpoint,
    session_id: i64,
    question: &str,
) -> Result<ProbeResult> {
    let session = Session::open(endpoint, Some(session_id))?;
    let turn_res = match drive_turn(&session, session_id, question) {
        Ok(res) => res,
        Err(err) => {
            disconnect(&session);
            return Err(err);
        }
    };
    let Some(first_block) = turn_res.first_block else {
        disconnect(&session);
        bail!(
            "probe turn {} on session {} returned no block range to rewind",
            turn_res.turn,
            session_id
        );
    };

    let rewind_frame = Frame::new(
        "post",
        "meta",
        json!({
            "name": "rewind",
            "content": {
                "session": session_id,
                "turn": turn_res.turn,
                "block": first_block,
            }
        }),
    );
    if !session.send(rewind_frame) {
        disconnect(&session);
        bail!("failed to send `post/meta` rewind for session {session_id}");
    }
    let reply = match wait_reply(&session, "post", "meta") {
        Ok(v) => v,
        Err(err) => {
            disconnect(&session);
            return Err(err).context("rewinding probe turn");
        }
    };
    disconnect(&session);

    let next_main_session = reply["session"]
        .as_i64()
        .with_context(|| format!("rewind reply missing session id: {reply}"))?;

    Ok(ProbeResult {
        answer: turn_res.reply,
        fork_session: session_id,
        next_main_session,
    })
}

fn drive_turn(session: &Session, session_id: i64, text: &str) -> Result<TurnResult> {
    if !session.send(Frame::new(
        "subscribe",
        "watch",
        json!({ "session": session_id }),
    )) {
        bail!("failed to send `subscribe/watch` for session {session_id}");
    }
    if !session.send(Frame::new(
        "subscribe",
        "submit",
        json!({ "session": session_id, "text": text }),
    )) {
        bail!("failed to send `subscribe/submit` for session {session_id}");
    }

    let mut turn: Option<i64> = None;
    let mut first_block: Option<i64> = None;
    let mut reply = String::new();
    let mut error_notice: Option<String> = None;

    while let Some(frame) = session.next() {
        if frame.kind == "local" && frame.name == "opened" {
            continue;
        }
        if frame.kind == "error" || frame.payload.get("error").is_some() {
            bail!("server error on session {session_id}: {}", frame.payload);
        }
        if frame.kind == "subscribe" && frame.name == "submit" {
            turn = frame.payload["turn"].as_i64();
            continue;
        }
        if frame.kind == "stream" && frame.name == "notice" {
            if frame.payload["text"]["kind"].as_str() == Some("error") {
                error_notice = Some(frame.payload["text"].to_string());
            }
            continue;
        }
        if frame.kind == "stream" && frame.name == "submit" {
            if frame.payload["kind"].as_str() == Some("text")
                && let Some(chunk) = frame.payload["text"].as_str()
            {
                reply.push_str(chunk);
            }
            if first_block.is_none()
                && let Some(first) = frame.payload["ranges"]
                    .as_array()
                    .and_then(|ranges| ranges.first())
                    .and_then(|pair| pair.as_array())
                    .and_then(|pair| pair.first())
                    .and_then(Value::as_i64)
            {
                first_block = Some(first);
            }
            if frame.payload["closed"].as_bool() == Some(true) {
                if let Some(t) = frame.payload["turn"].as_i64() {
                    turn = Some(t);
                }
                if reply.is_empty()
                    && let Some(notice) = error_notice
                {
                    bail!("turn failed on session {session_id}: {notice}");
                }
                return Ok(TurnResult {
                    reply,
                    turn: turn.unwrap_or(0),
                    first_block,
                });
            }
        }
    }

    bail!("connection closed before turn completed on session {session_id}");
}

fn wait_reply(session: &Session, expected_kind: &str, expected_name: &str) -> Result<Value> {
    while let Some(frame) = session.next() {
        if frame.kind == "local" && frame.name == "opened" {
            continue;
        }
        if frame.kind == "error" || frame.payload.get("error").is_some() {
            bail!("server error: {}", frame.payload);
        }
        if frame.kind == expected_kind && frame.name == expected_name {
            return Ok(frame.payload);
        }
    }
    bail!("connection closed while waiting for `{expected_kind}/{expected_name}` reply");
}

fn disconnect(session: &Session) {
    session.close();
    session.hang_up();
}
