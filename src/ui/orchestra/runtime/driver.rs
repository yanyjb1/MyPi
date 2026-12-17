// Short-lived IPC session driver: open on demand, run one turn (or probe+rewind), recover failed
// turns by rewinding before the user message and tagging the failed branch `[FAIL]`, then disconnect.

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
pub(crate) struct TurnFailure {
    pub error: String,
    pub turn: Option<i64>,
    pub first_block: Option<i64>,
}

impl TurnFailure {
    fn plain(error: String) -> Self {
        Self {
            error,
            turn: None,
            first_block: None,
        }
    }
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
        json!({ "name": role_name, "card": card_text }),
    );

    let reply = send_and_wait(&session, Frame::new("post", "init", Value::Object(payload)))
        .with_context(|| format!("creating session for role `{role_name}`"))?;
    disconnect(&session);

    reply["session"]
        .as_i64()
        .with_context(|| format!("`post/init` reply missing session id: {reply}"))
}

// Resume an existing session, submit one user message, collect assistant text, and disconnect.
pub(crate) fn run_turn(
    endpoint: Endpoint,
    session_id: i64,
    text: &str,
) -> std::result::Result<TurnResult, TurnFailure> {
    let session = Session::open(endpoint, Some(session_id))
        .map_err(|e| TurnFailure::plain(format!("cannot open session {session_id}: {e}")))?;
    let res = drive_turn(&session, session_id, text);
    disconnect(&session);
    res
}

// Rewind a failed turn back to just before its user message, tag the abandoned failed session with
// `fail_label`, and return the clean main session id ready for retry or `--resume`.
pub(crate) fn recover_failed_turn(
    endpoint: Endpoint,
    session_id: i64,
    failure: &TurnFailure,
    fail_label: &str,
) -> Result<i64> {
    let Some(turn) = failure.turn else {
        return Ok(session_id);
    };
    let first_block = match failure.first_block {
        Some(b) => Some(b),
        None => lookup_turn_first_block(endpoint.clone(), session_id, turn)?,
    };
    let Some(first_block) = first_block else {
        return Ok(session_id);
    };

    let session = Session::open(endpoint.clone(), Some(session_id))?;
    let next_session = send_rewind(&session, session_id, turn, first_block);
    disconnect(&session);
    let next_session = next_session?;

    if next_session != session_id {
        let _ = rename_session(endpoint, session_id, fail_label);
    }
    Ok(next_session)
}

// Ask one probe question on the current main session, then rewind so the probe stays on the
// original session as a preserved fork while the returned session becomes the clean main line.
pub(crate) fn probe_turn(
    endpoint: Endpoint,
    session_id: i64,
    question: &str,
) -> std::result::Result<ProbeResult, TurnFailure> {
    let session = Session::open(endpoint, Some(session_id))
        .map_err(|e| TurnFailure::plain(format!("cannot open session {session_id}: {e}")))?;
    let turn_res = match drive_turn(&session, session_id, question) {
        Ok(res) => res,
        Err(err) => {
            disconnect(&session);
            return Err(err);
        }
    };
    let Some(first_block) = turn_res.first_block else {
        disconnect(&session);
        return Err(TurnFailure {
            error: format!(
                "probe turn {} on session {} returned no block range to rewind",
                turn_res.turn, session_id
            ),
            turn: Some(turn_res.turn),
            first_block: None,
        });
    };

    let next_main_session = send_rewind(&session, session_id, turn_res.turn, first_block);
    disconnect(&session);
    let next_main_session = next_main_session.map_err(|e| TurnFailure {
        error: format!("rewinding probe turn failed: {e}"),
        turn: Some(turn_res.turn),
        first_block: Some(first_block),
    })?;

    Ok(ProbeResult {
        answer: turn_res.reply,
        fork_session: session_id,
        next_main_session,
    })
}

fn drive_turn(
    session: &Session,
    session_id: i64,
    text: &str,
) -> std::result::Result<TurnResult, TurnFailure> {
    if !session.send(Frame::new(
        "subscribe",
        "watch",
        json!({ "session": session_id }),
    )) {
        return Err(TurnFailure::plain(format!(
            "failed to send `subscribe/watch` for session {session_id}"
        )));
    }
    if !session.send(Frame::new(
        "subscribe",
        "submit",
        json!({ "session": session_id, "text": text }),
    )) {
        return Err(TurnFailure::plain(format!(
            "failed to send `subscribe/submit` for session {session_id}"
        )));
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
            return Err(TurnFailure {
                error: format!("server error on session {session_id}: {}", frame.payload),
                turn,
                first_block,
            });
        }
        if frame.kind == "subscribe" && frame.name == "submit" {
            turn = frame.payload["turn"].as_i64();
        } else if frame.kind == "stream" && frame.name == "notice" {
            if frame.payload["text"]["kind"].as_str() == Some("error") {
                error_notice = Some(frame.payload["text"].to_string());
            }
        } else if frame.kind == "stream" && frame.name == "submit" {
            if frame.payload["kind"].as_str() == Some("text")
                && let Some(chunk) = frame.payload["text"].as_str()
            {
                reply.push_str(chunk);
            }
            if first_block.is_none() {
                first_block = first_block_from_ranges(&frame.payload["ranges"]);
            }
            if frame.payload["closed"].as_bool() == Some(true) {
                if let Some(t) = frame.payload["turn"].as_i64() {
                    turn = Some(t);
                }
                if let Some(notice) = error_notice {
                    return Err(TurnFailure {
                        error: format!("turn failed on session {session_id}: {notice}"),
                        turn,
                        first_block,
                    });
                }
                return Ok(TurnResult {
                    reply,
                    turn: turn.unwrap_or(0),
                    first_block,
                });
            }
        }
    }

    Err(TurnFailure {
        error: format!("connection closed before turn completed on session {session_id}"),
        turn,
        first_block,
    })
}

fn lookup_turn_first_block(endpoint: Endpoint, session_id: i64, turn: i64) -> Result<Option<i64>> {
    let session = Session::open(endpoint, Some(session_id))?;
    let reply = send_and_wait(
        &session,
        Frame::new("call", "init", json!({ "session": session_id })),
    );
    disconnect(&session);
    let reply = reply?;
    Ok(reply["structure"].as_array().and_then(|turns| {
        turns.iter().find_map(|entry| {
            (entry["turn"].as_i64() == Some(turn))
                .then(|| first_block_from_ranges(&entry["ranges"]))
                .flatten()
        })
    }))
}

fn send_rewind(session: &Session, session_id: i64, turn: i64, first_block: i64) -> Result<i64> {
    let frame = Frame::new(
        "post",
        "meta",
        json!({
            "name": "rewind",
            "content": { "session": session_id, "turn": turn, "block": first_block }
        }),
    );
    let reply = send_and_wait(session, frame).context("rewinding turn")?;
    reply["session"]
        .as_i64()
        .with_context(|| format!("rewind reply missing session id: {reply}"))
}

fn rename_session(endpoint: Endpoint, session_id: i64, name: &str) -> Result<()> {
    let session = Session::open(endpoint, Some(session_id))?;
    let frame = Frame::new(
        "post",
        "meta",
        json!({ "name": "name", "content": { "session": session_id, "name": name } }),
    );
    let res = send_and_wait(&session, frame).map(|_| ());
    disconnect(&session);
    res
}

fn send_and_wait(session: &Session, frame: Frame) -> Result<Value> {
    let (kind, name) = (frame.kind.clone(), frame.name.clone());
    if !session.send(frame) {
        bail!("failed to send `{kind}/{name}`");
    }
    while let Some(reply) = session.next() {
        if reply.kind == "local" && reply.name == "opened" {
            continue;
        }
        if reply.kind == "error" || reply.payload.get("error").is_some() {
            bail!("server error: {}", reply.payload);
        }
        if reply.kind == kind && reply.name == name {
            return Ok(reply.payload);
        }
    }
    bail!("connection closed while waiting for `{kind}/{name}` reply");
}

fn first_block_from_ranges(ranges: &Value) -> Option<i64> {
    ranges.as_array()?.first()?.as_array()?.first()?.as_i64()
}

fn disconnect(session: &Session) {
    session.close();
    session.hang_up();
}
