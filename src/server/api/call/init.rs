// `init` — the whole structure, plus the newest blocks.

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;

use crate::ipc::contract::Outgoing;
use crate::server::api::{Api, Refuse};

const LATEST: usize = 32;

#[derive(Serialize)]
struct InitReply {
    session: i64,
    structure: Vec<Value>,
    blocks: Vec<Value>,
    branches: Vec<Value>,
    todo: Value,
    effort: &'static str,
}

pub(crate) fn answer(api: &Api, session: i64) -> Result<Outgoing, Refuse> {
    let reader = api.reader()?;
    let (structure, blocks, branches) = reader.tree_init(session, LATEST)?;
    drop(reader);

    let todo = api.ledger().todo(session)?;
    let todo = if todo.is_empty() {
        Value::Null
    } else {
        serde_json::to_value(&todo).map_err(|_| Refuse::new("internal"))?
    };
    // The effort is memory-only: a booked session's rung lives on its request config, an unbooked one has none, so a fresh front end learns it here rather than from a row.
    let effort = api.ledger().effort_value(session);
    Ok(Outgoing::stream(
        "call",
        "init",
        InitReply {
            session,
            structure,
            blocks,
            branches,
            todo,
            effort,
        },
    ))
}
