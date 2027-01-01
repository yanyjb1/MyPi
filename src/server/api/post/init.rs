// `init` — the session row, its request archive, and the loop's booking.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::agent::r#loop::Birth;
use crate::server::agent::tools::registry;
use crate::server::agent::tools::subagent::{FINAL, TASK};
use crate::server::api::route::{opt_str_of, str_of};
use crate::server::api::{Api, Refuse};
use crate::server::storage::{Ref, RequestMeta, Row, Submit};

use super::emit;

pub(crate) fn apply(api: &Api, ask: &Value) -> Result<Value, Refuse> {
    // A user-picked directory only has to exist; a carried-over one may land in the temp dir.
    let raw = str_of(ask, "cwd")?;
    let fallback = ask
        .get("fallback")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let cwd = match fallback {
        true => crate::server::agent::tools::workspace::launch_dir(raw),
        false => crate::server::agent::tools::workspace::resolve_dir(Path::new(""), raw)
            .map_err(|_| Refuse::new("cwd_unusable").args(json!({"path": raw})))?,
    };
    let asked = PathBuf::from(raw.trim());
    let moved: Option<String> = (cwd != asked).then(|| cwd.to_string_lossy().into_owned());
    let name = opt_str_of(ask, "name")?.map(str::to_string);
    let profile = opt_str_of(ask, "profile")?.map(str::to_string);
    // A rung the front end picked before this row existed: the row opens with it.
    let effort = match ask.get("effort").and_then(Value::as_str) {
        Some(raw) => crate::server::config::Effort::parse(raw)
            .ok_or_else(|| Refuse::new("effort_unknown").args(json!({"effort": raw})))?,
        None => crate::server::config::Effort::Auto,
    };
    let stated = match ask.get("model") {
        Some(value) if !value.is_null() => Some(emit::model_of(value)?),
        _ => None,
    };
    let vars = parse_vars(ask.get("vars"))?;

    let cfg = api.cfg();
    let resolved = cfg.resolve_profile(profile.as_deref(), &cwd)?;
    let (provider, model) = match stated {
        Some(pair) => pair,
        None => {
            let default = cfg
                .default_model()
                .ok_or_else(|| Refuse::new("no_default_model"))?;
            (default.provider_name, default.entry.id)
        }
    };
    // A main session never resolves the child's `final`: no name, no manual, whatever the profile lists.
    let tools: Vec<String> = resolved
        .tools
        .unwrap_or_else(registry::defaults)
        .into_iter()
        .filter(|name| name != FINAL.name)
        .collect();
    let manuals = Arc::new(registry::roster(&tools));
    let tools_json = serde_json::to_string(&*manuals).map_err(|_| Refuse::new("internal"))?;

    let mut system = match vars.as_ref() {
        Some(map) if !map.is_empty() => render_vars(&resolved.system, map),
        _ => resolved.system,
    };
    if cfg.get(crate::server::config::KEY_CONFIG_SERVER_AGENT_SKILL_AUTO_INJECTION) {
        let index = crate::server::agent::tools::skill::index(&cwd);
        if !index.is_empty() {
            system.push_str("\n\n");
            system.push_str(&index);
        }
    }
    if tools.iter().any(|name| name == TASK.name)
        && cfg.get(crate::server::config::KEY_CONFIG_SERVER_AGENT_SUBAGENT_TEMPLATE_AUTO_INJECTION)
    {
        let global_agents = cfg
            .paths()
            .global_root()
            .map(|root| root.join("agents"))
            .unwrap_or_default();
        let index = crate::server::agent::tools::subagent::global_index(&global_agents);
        if !index.is_empty() {
            system.push_str("\n\n");
            system.push_str(&index);
        }
    }
    let landed = api.writer().push(Submit {
        rows: vec![
            Row::Request {
                meta: RequestMeta {
                    model: model.clone(),
                    provider: provider.clone(),
                    system: system.clone(),
                    tools_json,
                    baseline_prompt: None,
                },
            },
            Row::Session {
                started_at: crate::platform::time::now_stamp(),
                cwd: cwd.to_string_lossy().into_owned(),
                model: Some((provider.clone(), model.clone())),
                name,
                anchor: None,
                meta: Some(Ref::Batch(0)),
                parent: None,
            },
        ],
    })?;
    let archive = landed.ids.first().copied().unwrap_or(0);
    let session = landed.ids.get(1).copied().unwrap_or(0);
    if session == 0 {
        return Err(Refuse::new("no_session_row"));
    }

    let resolved_model = api.cfg().model_by_id(&format!("{provider}:{model}"));
    let vision = resolved_model
        .as_ref()
        .map(|resolved| resolved.entry.vision)
        .unwrap_or(false);
    let sampling = resolved_model
        .as_ref()
        .map(|resolved| resolved.entry.sampling)
        .unwrap_or_default();
    let auto_compact = resolved_model
        .as_ref()
        .and_then(|resolved| resolved.entry.auto_compact);
    api.ledger().book(Birth {
        session,
        provider,
        model,
        system,
        tools,
        manuals,
        compact: resolved.compact_instruction,
        effort,
        sampling,
        auto_compact,
        vision,
        meta: Some(archive),
        cwd,
    })?;
    let mut reply = json!({"session": session});
    if let Some(relanded) = moved {
        reply["cwd"] = Value::String(relanded);
    }
    Ok(reply)
}

fn parse_vars(raw: Option<&Value>) -> Result<Option<HashMap<String, String>>, Refuse> {
    let Some(value) = raw else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(map) = value.as_object() else {
        return Err(Refuse::new("payload_key_bad").args(json!({"key": "vars"})));
    };
    let mut out = HashMap::with_capacity(map.len());
    for (k, v) in map {
        let Some(text) = v.as_str() else {
            return Err(Refuse::new("payload_key_bad").args(json!({"key": "vars"})));
        };
        out.insert(k.clone(), text.to_string());
    }
    Ok(Some(out))
}

// Single-pass `{{key}}` replacement; keys absent from `vars` stay untouched.
fn render_vars(template: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let Some(close) = after.find("}}") else {
            out.push_str(&rest[open..]);
            return out;
        };
        let key = &after[..close];
        if let Some(value) = vars.get(key) {
            out.push_str(value);
        } else {
            out.push_str("{{");
            out.push_str(key);
            out.push_str("}}");
        }
        rest = &after[close + 2..];
    }
    out.push_str(rest);
    out
}
