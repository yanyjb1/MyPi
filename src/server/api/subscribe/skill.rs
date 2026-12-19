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

// The parts in order before the user's words, one blank line between; `None` when every part is empty.
pub(crate) fn lead(
    body: Option<String>,
    prepare: Option<String>,
    prefix: Option<String>,
) -> Option<String> {
    let head = [body, prepare]
        .into_iter()
        .flatten()
        .map(|part| part.trim_end().to_string())
        .reduce(|a, b| a + "\n\n" + &b);
    match (head, prefix) {
        (Some(head), Some(prefix)) => Some(format!("{head}\n\n{prefix}")),
        (head, prefix) => head.or(prefix),
    }
}

// Where the session stands: the booked handle's directory, else the session row's.
pub(crate) fn cwd(api: &Api, session: i64) -> Result<PathBuf, Refuse> {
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
