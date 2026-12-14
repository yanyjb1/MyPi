// `audit` — answer a pending tool approval request on a session.

use anyhow::Result;
use serde_json::Value;

use crate::server::api::route::{i64_of, opt_str_of, str_of};
use crate::server::api::{Api, Refuse};

pub(crate) fn apply(api: &Api, ask: &Value) -> Result<(), Refuse> {
    let session = i64_of(ask, "session")?;
    let id = str_of(ask, "id")?;
    let decision = str_of(ask, "decision")?;
    let reason = opt_str_of(ask, "reason")?.map(str::to_string);
    api.audit().resolve(session, id, decision, reason);
    Ok(())
}
