// `init` — the whole structure, plus the newest blocks.

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::api::{Api, Refuse};

const LATEST: usize = 32;

pub(crate) fn answer(api: &Api, session: i64) -> Result<Value, Refuse> {
    let reader = api.reader()?;
    let (structure, blocks, branches) = reader.tree_init(session, LATEST)?;
    drop(reader);
    crate::platform::mem::reclaim();

    let todo = api.ledger().todo(session)?;
    let todo = if todo.is_empty() {
        Value::Null
    } else {
        serde_json::to_value(&todo).map_err(|_| Refuse::new("internal"))?
    };
    // The effort is memory-only: a booked session's rung lives on its request config, an unbooked one has none, so a fresh front end learns it here rather than from a row.
    let effort = api.ledger().effort_value(session);
    Ok(json!({
        "session": session,
        "structure": structure,
        "blocks": blocks,
        "branches": branches,
        "todo": todo,
        "effort": effort,
    }))
}
