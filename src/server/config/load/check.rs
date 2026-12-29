// Cross-key checks on the merged values; a wrong choice warns and falls to the next usable one.

use std::collections::HashSet;

use serde_yaml::Mapping;

use super::super::aliases;
use super::super::model::ModelsConfig;
use super::super::notice::{ConfigNotice, warn};
use super::super::registry::{self, Value};
use super::super::schema::{
    KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES, KEY_CONFIG_SERVER_API_DEFAULT_MODEL,
    KEY_CONFIG_SERVER_REQUEST_STREAMING, STREAMING,
};
use super::types::Effective;

pub(super) fn walk_unknown(
    map: &Mapping,
    prefix: &str,
    file: &str,
    notices: &mut Vec<ConfigNotice>,
    warned: &mut HashSet<String>,
) {
    for (key, value) in map {
        let Some(name) = key.as_str() else { continue };
        let full = format!("{prefix}.{name}");
        if registry::is_config_key(&full) {
            continue;
        }
        if registry::is_config_prefix(&full) {
            match value.as_mapping() {
                Some(sub) => walk_unknown(sub, &full, file, notices, warned),
                None => {
                    if warned.insert(full.clone()) {
                        notices.push(warn(&full, file, "config_expected_mapping", "ignored"));
                    }
                }
            }
        } else if warned.insert(full.clone()) {
            notices.push(warn(&full, file, "config_unknown_key", "ignored"));
        }
    }
}

// Checks the merge cannot answer one key at a time: alias syntax, the streaming mode, the default
// model. A bad or duplicated alias is dropped from the list, never fatal.
pub(super) fn check(values: &mut Effective, models: &ModelsConfig) {
    let listed = match values
        .values
        .get(KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES.full())
    {
        Some(Value::List(entries)) => Some(entries.clone()),
        _ => None,
    };
    if let Some(entries) = listed {
        let mut kept: Vec<String> = Vec::with_capacity(entries.len());
        let mut seen: HashSet<String> = HashSet::new();
        for entry in entries {
            match aliases::split(&entry) {
                Ok((name, _)) => {
                    if seen.insert(name) {
                        kept.push(entry);
                    } else {
                        values.notices.push(warn(
                            KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES.full(),
                            "(merged)",
                            "config_alias_duplicate",
                            "dropped",
                        ));
                    }
                }
                Err(_) => values.notices.push(warn(
                    KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES.full(),
                    "(merged)",
                    "config_alias_bad",
                    "dropped",
                )),
            }
        }
        values.values.insert(
            KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES.full(),
            Value::List(kept),
        );
    }
    if let Some(Value::Text(mode)) = values
        .values
        .get(KEY_CONFIG_SERVER_REQUEST_STREAMING.full())
        .cloned()
        && !STREAMING.contains(&mode.as_str())
    {
        values.notices.push(warn(
            KEY_CONFIG_SERVER_REQUEST_STREAMING.full(),
            "(merged)",
            "config_unknown_mode",
            STREAMING[0],
        ));
        values.values.insert(
            KEY_CONFIG_SERVER_REQUEST_STREAMING.full(),
            Value::Text(STREAMING[0].to_string()),
        );
    }
    if let Some(Value::Text(address)) = values
        .values
        .get(KEY_CONFIG_SERVER_API_DEFAULT_MODEL.full())
        .cloned()
        && models.model_by_id(&address).is_none()
    {
        let fallback = models
            .alphabetical_default()
            .map(|m| format!("{}:{}", m.provider_name, m.entry.id));
        values.notices.push(warn(
            KEY_CONFIG_SERVER_API_DEFAULT_MODEL.full(),
            "(merged)",
            "config_model_unresolved",
            fallback.as_deref().unwrap_or("none"),
        ));
        match fallback {
            Some(address) => {
                values.values.insert(
                    KEY_CONFIG_SERVER_API_DEFAULT_MODEL.full(),
                    Value::Text(address),
                );
            }
            None => {
                values
                    .values
                    .insert(KEY_CONFIG_SERVER_API_DEFAULT_MODEL.full(), Value::Null);
            }
        }
    }
}
