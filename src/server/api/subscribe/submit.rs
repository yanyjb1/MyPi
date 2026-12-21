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
            super::prepare::text(api, session, ask)?,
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

struct ClaimGuard<'a> {
    api: &'a Api,
    claim: Option<crate::server::api::relay::Claim>,
}

impl Drop for ClaimGuard<'_> {
    fn drop(&mut self) {
        if let Some(claim) = self.claim.take() {
            self.api.relay().release(&claim);
        }
    }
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
    let claim = api
        .relay()
        .claim(conn, session, viewer, opened_by)
        .ok_or_else(|| Refuse::new("busy"))?;
    let mut guard = ClaimGuard {
        api,
        claim: Some(claim),
    };
    let reader = api.reader()?;
    let row = reader
        .session(session)?
        .ok_or_else(|| Refuse::new("no_session").args(serde_json::json!({"session": session})))?;
    drop(reader);
    if row["anchor"].is_i64() {
        return Err(Refuse::new("child_message"));
    }
    // A compaction opens with no words of the user's: nobody else has a block to draw for it.
    let (opening, prefix, suffix) = match &message {
        Message::Submit {
            prefix,
            text,
            suffix,
        } => (text.clone(), prefix.clone(), suffix.clone()),
        Message::Compact { .. } => (String::new(), None, None),
    };
    api.ensure_booked(session)?;
    if let Some(effort) = effort {
        api.ledger().apply_effort(session, effort);
    }
    let turn = api.ledger().deliver(session, message)?;
    if let Some(claim) = guard.claim.take() {
        api.relay().opened(
            &claim,
            viewer,
            turn,
            opened_by,
            &opening,
            prefix.as_deref(),
            suffix.as_deref(),
        );
    }
    let mut reply = json!({"turn": turn});
    if let Some(object) = reply.as_object_mut() {
        if let Some(prefix) = prefix.filter(|s| !s.is_empty()) {
            object.insert("prefix".to_string(), json!(prefix));
        }
        if let Some(suffix) = suffix.filter(|s| !s.is_empty()) {
            object.insert("suffix".to_string(), json!(suffix));
        }
    }
    Ok(reply)
}
