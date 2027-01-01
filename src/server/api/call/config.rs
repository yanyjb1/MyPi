// `config` — one key's value, or a model's whole display entry.

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::api::{Api, Refuse};
use crate::server::config::ResolvedModel;

// A keyed answer: the caller never has to remember what it asked for.
pub(crate) fn answer(api: &Api, key: &str) -> Result<Value, Refuse> {
    Ok(json!({"key": key, "value": value(api, key)?}))
}

fn value(api: &Api, key: &str) -> Result<Value, Refuse> {
    let cfg = api.cfg();
    // A bare model address answers the whole entry: one round trip per model change.
    if let Some(address) = key.strip_prefix("models.model.")
        && let Some(model) = cfg.model_by_id(address)
    {
        return Ok(entry(&model));
    }
    cfg.get_json(key)
        .map_err(|_| Refuse::new("config_key_unknown").args(json!({"key": key})))
}

// Everything a front end draws for one model.
fn entry(model: &ResolvedModel) -> Value {
    let entry = &model.entry;
    json!({
        "provider": model.provider_name,
        "address": format!("{}:{}", model.provider_name, entry.id),
        "id": entry.id,
        "name": entry.display_name(),
        "contextWindow": entry.context_window,
        "maxOutputTokens": entry.max_output_tokens,
        "autoCompact": entry.auto_compact,
        "vision": entry.vision,
        "reasoningEfforts": entry
            .efforts
            .iter()
            .map(|rung| rung.as_str())
            .collect::<Vec<_>>(),
        "currency": entry.currency.as_str(),
        "multiplied": entry.is_multiplied(0, Some(&crate::platform::time::now_stamp())),
        "cost": {
            "input": entry.cost.input,
            "output": entry.cost.output,
            "cacheRead": entry.cost.cache_read,
            "cacheWrite": entry.cost.cache_write,
        },
    })
}
