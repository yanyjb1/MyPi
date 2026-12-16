// `init` — the session row, its request archive, and the loop's booking.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::agent::r#loop::Birth;
use crate::server::agent::tools::registry;
use crate::server::agent::tools::subagent::FINAL;
use crate::server::api::route::{opt_str_of, str_of};
use crate::server::api::{Api, Refuse};
use crate::server::config::Sampling;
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
    let session_sampling = parse_sampling(ask.get("sampling"))?;
    let sampling_json = (!session_sampling.is_empty())
        .then(|| serde_json::to_string(&session_sampling))
        .transpose()
        .map_err(|_| Refuse::new("internal"))?;

    let cfg = api.cfg();
    let resolved = cfg.resolve_profile(profile.as_deref(), &cwd)?;
    let (provider, model) = match stated {
        Some(pair) => pair,
        None => {
            let default = cfg
                .default_model(profile.as_deref(), &cwd)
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
    if cfg.skill_auto_injection() {
        let index = crate::server::agent::tools::skill::index(&cwd);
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
                sampling: sampling_json,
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
        .unwrap_or_default()
        .merge(session_sampling);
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

fn parse_sampling(raw: Option<&Value>) -> Result<Sampling, Refuse> {
    let Some(value) = raw else {
        return Ok(Sampling::default());
    };
    if value.is_null() {
        return Ok(Sampling::default());
    }
    let Some(map) = value.as_object() else {
        return Err(Refuse::new("payload_key_bad").args(json!({"key": "sampling"})));
    };
    let mut out = Sampling::default();
    for (k, v) in map {
        if v.is_null() {
            continue;
        }
        match k.as_str() {
            "temperature" => match v.as_f64() {
                Some(n) if n.is_finite() => out.temperature = Some(n),
                _ => return Err(Refuse::new("payload_key_bad").args(json!({"key": "sampling"}))),
            },
            "top_p" => match v.as_f64() {
                Some(n) if n.is_finite() => out.top_p = Some(n),
                _ => return Err(Refuse::new("payload_key_bad").args(json!({"key": "sampling"}))),
            },
            "seed" => match v.as_i64() {
                Some(n) => out.seed = Some(n),
                None => return Err(Refuse::new("payload_key_bad").args(json!({"key": "sampling"}))),
            },
            _ => return Err(Refuse::new("payload_key_bad").args(json!({"key": "sampling"}))),
        }
    }
    Ok(out)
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{parse_sampling, render_vars};
    use crate::server::config::Sampling;
    use serde_json::json;

    #[test]
    fn render_vars_replaces_known_only_in_single_pass() {
        let vars = HashMap::from([
            ("name".to_string(), "阿Q".to_string()),
            ("card".to_string(), "含{{name}}字样".to_string()),
        ]);
        let rendered = render_vars("你是{{name}}，身份：{{card}}，保留{{unknown}}和{{unclosed", &vars);
        assert_eq!(
            rendered,
            "你是阿Q，身份：含{{name}}字样，保留{{unknown}}和{{unclosed"
        );
    }

    #[test]
    fn parse_sampling_validates_fields() {
        let parsed = parse_sampling(Some(&json!({"temperature": 0.6, "seed": 7}))).ok().unwrap();
        assert_eq!(
            parsed,
            Sampling {
                temperature: Some(0.6),
                top_p: None,
                seed: Some(7),
            }
        );
        assert!(parse_sampling(Some(&json!({"unknown": 1}))).is_err());
        assert!(parse_sampling(Some(&json!({"seed": 1.5}))).is_err());
    }
}
