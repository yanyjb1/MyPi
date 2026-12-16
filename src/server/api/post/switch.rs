// `switch` — this session's model.

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::agent::r#loop::Change;
use crate::server::api::route::i64_of;
use crate::server::api::{Api, Refuse};
use crate::server::config::Sampling;

use super::emit;

pub(crate) fn apply(api: &Api, viewer: &str, ask: &Value) -> Result<Value, Refuse> {
    let session = i64_of(ask, "session")?;
    let (provider, model) = emit::model_of(ask.get("model").ok_or_else(|| {
        Refuse::new("payload_key_missing").args(serde_json::json!({"key": "model"}))
    })?)?;
    let resolved = api
        .cfg()
        .model_by_id(&format!("{provider}:{model}"))
        .ok_or_else(|| {
            Refuse::new("model_unknown")
                .args(serde_json::json!({"address": format!("{provider}:{model}")}))
        })?;
    emit::require_writer(api, viewer, session)?;
    let session_sampling: Sampling = api
        .reader()?
        .session(session)?
        .and_then(|row| row.get("sampling").cloned())
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let sampling = resolved.entry.sampling.merge(session_sampling);
    let address = format!("{provider}:{model}");
    api.ledger().change(
        session,
        Change::Model {
            provider,
            model,
            vision: resolved.entry.vision,
            sampling,
        },
    )?;
    Ok(json!({"model": address}))
}
