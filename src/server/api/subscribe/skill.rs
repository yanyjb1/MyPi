// The skill a submit or a mailbox letter names, resolved here so no front end reads a skill folder.

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::agent::tools::skill;
use crate::server::api::route::opt_str_of;
use crate::server::api::{Api, Refuse};

// The body of the skill this ask names, ready to lead its message; `None` = no skill asked for.
pub(crate) fn body(api: &Api, session: i64, ask: &Value) -> Result<Option<String>, Refuse> {
    let Some(id) = opt_str_of(ask, "skill")? else {
        return Ok(None);
    };
    let text = skill::read(&cwd(api, session)?, id)
        .ok_or_else(|| Refuse::new("skill_unknown").args(json!({"name": id})))?;
    Ok(Some(text))
}

// The skill body in front of whatever the ask already carried as its prefix, one blank line between.
pub(crate) fn lead(body: Option<String>, prefix: Option<String>) -> Option<String> {
    let Some(body) = body else {
        return prefix;
    };
    let mut out = String::with_capacity(body.len() + 2);
    out.push_str(body.trim_end());
    out.push_str("\n\n");
    if let Some(prefix) = prefix {
        out.push_str(&prefix);
    }
    Some(out)
}

// Where the session stands: the booked handle's directory, else the session row's.
fn cwd(api: &Api, session: i64) -> Result<PathBuf, Refuse> {
    if let Some(cwd) = api.ledger().cwd(session) {
        return Ok(cwd);
    }
    let reader = api.reader()?;
    let row = reader
        .session(session)?
        .ok_or_else(|| Refuse::new("no_session").args(json!({"session": session})))?;
    row["cwd"]
        .as_str()
        .map(PathBuf::from)
        .ok_or_else(|| Refuse::new("no_cwd"))
}
