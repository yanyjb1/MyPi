// `submit` — open a turn and take the session's writer slot.

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::agent::r#loop::Message;
use crate::server::api::route::{i64_of, opt_str_of, str_of};
use crate::server::api::{Api, Refuse};

pub(crate) fn apply(api: &Api, conn: u64, viewer: &str, ask: &Value) -> Result<Value, Refuse> {
    let session = i64_of(ask, "session")?;
    let message = Message::Submit {
        prefix: super::skill::lead(
            super::skill::body(api, session, ask)?,
            opt_str_of(ask, "prefix")?.map(str::to_string),
        ),
        text: str_of(ask, "text")?.to_string(),
        suffix: opt_str_of(ask, "suffix")?.map(str::to_string),
    };
    let effort = opt_str_of(ask, "effort")?
        .map(|raw| {
            crate::server::config::Effort::parse(raw)
                .ok_or_else(|| Refuse::new("effort_unknown").args(json!({"effort": raw})))
        })
        .transpose()?;
    open(api, conn, viewer, session, message, effort, "submit")
}

// Shared by `submit` and `compact`: one turn, one writer.
pub(crate) fn open(
    api: &Api,
    conn: u64,
    viewer: &str,
    session: i64,
    message: Message,
    effort: Option<crate::server::config::Effort>,
    opened_by: &'static str,
) -> Result<Value, Refuse> {
    if api.relay().busy(session) {
        return Err(Refuse::new("busy"));
    }
    let reader = api.reader()?;
    let row = reader
        .session(session)?
        .ok_or_else(|| Refuse::new("no_session").args(serde_json::json!({"session": session})))?;
    drop(reader);
    if row["anchor"].is_i64() {
        return Err(Refuse::new("child_message"));
    }
    // A compaction opens with no words of the user's: nobody else has a block to draw for it.
    let opening = match &message {
        Message::Submit { text, .. } => text.clone(),
        Message::Compact { .. } => String::new(),
    };
    api.ensure_booked(session)?;
    if let Some(effort) = effort {
        api.ledger().apply_effort(session, effort);
    }
    let turn = api.ledger().deliver(session, message)?;
    api.relay()
        .open(conn, session, viewer, turn, opened_by, &opening);
    Ok(json!({"turn": turn}))
}
