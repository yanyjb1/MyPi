// `rewind` — cut the session before a block, pruning in place or forking a new branch.

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::api::route::i64_of;
use crate::server::api::{Api, Refuse};
use crate::server::storage::Target;

use super::emit;

pub(crate) fn apply(api: &Api, viewer: &str, ask: &Value) -> Result<Value, Refuse> {
    let session = i64_of(ask, "session")?;
    let turn = i64_of(ask, "turn")?;
    let block = i64_of(ask, "block")?;
    emit::require_writer(api, viewer, session)?;
    if api.relay().busy(session) {
        return Err(Refuse::new("busy"));
    }
    let prune = api
        .cfg()
        .get(crate::server::config::KEY_CONFIG_SERVER_PRUNE_ON_REWIND);
    let target_session = api.writer().rewind(Target {
        session,
        turn,
        block,
        prune,
    })?;
    if target_session == session {
        api.ledger().forget(session);
    }
    Ok(json!({"session": target_session, "turn": turn, "block": block}))
}
