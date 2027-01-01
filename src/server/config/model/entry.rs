// One model entry, parsed with warnings.

use serde_json::json;
use serde_yaml::{Mapping, Value as Yaml};

use crate::server::config::Effort;

use super::super::notice::{ConfigNotice, warn, warn_args};
use super::fields;
use super::parse::unknown_keys;
use super::sampling::Sampling;
use super::types::{Cost, Currency, ModelEntry, MultiplyRule, TimeWindow};

pub(super) fn parse_model(
    raw: &Yaml,
    base: &str,
    file: &str,
    notices: &mut Vec<ConfigNotice>,
) -> Option<ModelEntry> {
    let map = raw.as_mapping()?;
    let key = format!("{base}.models");
    unknown_keys(map, fields::MODEL, &key, file, notices);
    let id = match map.get("id") {
        None => {
            notices.push(warn(&key, file, "config_id_missing", "entry skipped"));
            return None;
        }
        Some(value) => match value.as_str() {
            Some(id) if !id.is_empty() => id.to_string(),
            Some(_) => {
                notices.push(warn(&key, file, "config_id_empty", "entry skipped"));
                return None;
            }
            None => {
                notices.push(warn(&key, file, "config_id_not_text", "entry skipped"));
                return None;
            }
        },
    };
    let name = match map.get("name") {
        None => String::new(),
        Some(value) => match value.as_str() {
            Some(name) => name.to_string(),
            None => {
                notices.push(warn(&key, file, "config_name_not_text", "id"));
                String::new()
            }
        },
    };
    let Some(context_window) = required_u64(map, "contextWindow", &key, file, notices) else {
        return None;
    };
    let Some(max_output_tokens) = required_u64(map, "maxOutputTokens", &key, file, notices) else {
        return None;
    };
    let currency = match map.get("currency").and_then(Yaml::as_str) {
        None => Currency::CNY,
        Some(raw) => match Currency::parse(raw) {
            Some(currency) => currency,
            None => {
                notices.push(warn_args(
                    &key,
                    file,
                    "config_currency_unknown",
                    "CNY",
                    json!({"currency": raw}),
                ));
                Currency::CNY
            }
        },
    };
    let vision = match map.get("vision") {
        None | Some(Yaml::Null) => false,
        Some(value) => match value.as_bool() {
            Some(flag) => flag,
            None => {
                notices.push(warn(&key, file, "config_vision_bad", "false"));
                false
            }
        },
    };
    let subagent = match map.get("subagent") {
        None | Some(Yaml::Null) => false,
        Some(value) => match value.as_bool() {
            Some(flag) => flag,
            None => {
                notices.push(warn(&key, file, "config_subagent_bad", "false"));
                false
            }
        },
    };
    let efforts = match map.get("reasoningEfforts") {
        None | Some(Yaml::Null) => Vec::new(),
        Some(Yaml::Sequence(list)) => {
            let mut out: Vec<Effort> = Vec::new();
            for item in list {
                let Some(raw) = item.as_str() else {
                    notices.push(warn(&key, file, "config_efforts_not_text", "dropped"));
                    continue;
                };
                match Effort::parse(raw) {
                    Some(Effort::Auto) => {
                        notices.push(warn(&key, file, "config_effort_auto", "dropped"))
                    }
                    Some(rung) if out.contains(&rung) => {}
                    Some(rung) => out.push(rung),
                    None => notices.push(warn_args(
                        &key,
                        file,
                        "config_effort_unknown",
                        "dropped",
                        json!({"effort": raw}),
                    )),
                }
            }
            out
        }
        Some(_) => {
            notices.push(warn(&key, file, "config_efforts_not_list", "none"));
            Vec::new()
        }
    };
    let cost = match map.get("cost") {
        None => Cost::default(),
        Some(raw) => parse_cost(raw, &key, file, notices),
    };
    let multiply = match map.get("multiply") {
        None | Some(Yaml::Null) => Vec::new(),
        Some(raw) => parse_multiply(raw, &key, file, notices),
    };
    let auto_compact = match map.get("auto_compact") {
        None | Some(Yaml::Null) => None,
        Some(value) => match value.as_u64() {
            Some(n) if n > 0 => Some(n),
            _ => {
                notices.push(warn(&key, file, "config_auto_compact_bad", "disabled"));
                None
            }
        },
    };
    let sampling = match map.get("sampling") {
        None | Some(Yaml::Null) => Sampling::default(),
        Some(raw) => parse_sampling(raw, &key, file, notices),
    };
    Some(ModelEntry {
        id,
        name,
        context_window,
        max_output_tokens,
        vision,
        subagent,
        efforts,
        currency,
        cost,
        multiply,
        auto_compact,
        sampling,
    })
}

fn parse_sampling(raw: &Yaml, base: &str, file: &str, notices: &mut Vec<ConfigNotice>) -> Sampling {
    let Some(map) = raw.as_mapping() else {
        notices.push(warn(base, file, "config_sampling_not_mapping", "absent"));
        return Sampling::default();
    };
    unknown_keys(
        map,
        fields::SAMPLING,
        &format!("{base}.sampling"),
        file,
        notices,
    );
    let mut sampling = Sampling::default();
    for (field, slot) in [
        ("temperature", &mut sampling.temperature),
        ("top_p", &mut sampling.top_p),
    ] {
        let Some(value) = map.get(field) else {
            continue;
        };
        if value.is_null() {
            continue;
        }
        match value.as_f64() {
            Some(number) if number.is_finite() => *slot = Some(number),
            _ => notices.push(warn_args(
                base,
                file,
                "config_sampling_not_number",
                "absent",
                json!({"field": field}),
            )),
        }
    }
    if let Some(value) = map.get("seed")
        && !value.is_null()
    {
        match value.as_i64() {
            Some(number) => sampling.seed = Some(number),
            None => notices.push(warn_args(
                base,
                file,
                "config_sampling_not_int",
                "absent",
                json!({"field": "seed"}),
            )),
        }
    }
    sampling
}

fn parse_cost(raw: &Yaml, base: &str, file: &str, notices: &mut Vec<ConfigNotice>) -> Cost {
    let Some(map) = raw.as_mapping() else {
        notices.push(warn(base, file, "config_cost_not_mapping", "zero prices"));
        return Cost::default();
    };
    unknown_keys(map, fields::COST, &format!("{base}.cost"), file, notices);
    let mut cost = Cost::default();
    for (field, slot) in [
        ("input", &mut cost.input),
        ("output", &mut cost.output),
        ("cacheRead", &mut cost.cache_read),
        ("cacheWrite", &mut cost.cache_write),
    ] {
        let Some(value) = map.get(field) else {
            continue;
        };
        match value.as_f64() {
            Some(number) if number >= 0.0 => *slot = number,
            Some(_) => {
                notices.push(warn_args(
                    base,
                    file,
                    "config_cost_negative",
                    "0",
                    json!({"field": field}),
                ));
            }
            None => {
                notices.push(warn_args(
                    base,
                    file,
                    "config_cost_not_number",
                    "0",
                    json!({"field": field}),
                ));
            }
        }
    }
    cost
}

fn parse_multiply(
    raw: &Yaml,
    base: &str,
    file: &str,
    notices: &mut Vec<ConfigNotice>,
) -> Vec<MultiplyRule> {
    let Some(list) = raw.as_sequence() else {
        notices.push(warn(base, file, "config_multiply_not_list", "none"));
        return Vec::new();
    };
    let mut out = Vec::with_capacity(list.len());
    for (idx, item) in list.iter().enumerate() {
        let key = format!("{base}.multiply[{idx}]");
        let Some(map) = item.as_mapping() else {
            notices.push(warn(&key, file, "config_multiply_not_mapping", "dropped"));
            continue;
        };
        unknown_keys(map, fields::MULTIPLY, &key, file, notices);
        let rate = match map.get("rate") {
            None | Some(Yaml::Null) => 2.0,
            Some(value) => match value.as_f64() {
                Some(number) if number.is_finite() && number > 0.0 => number,
                _ => {
                    notices.push(warn(&key, file, "config_multiply_rate_bad", "dropped"));
                    continue;
                }
            },
        };
        let window = match map.get("window") {
            None | Some(Yaml::Null) => None,
            Some(value) => match value.as_str().and_then(TimeWindow::parse) {
                Some(w) => Some(w),
                None => {
                    notices.push(warn(&key, file, "config_multiply_window_bad", "ignored"));
                    None
                }
            },
        };
        let context_above = match map.get("context_above") {
            None | Some(Yaml::Null) => None,
            Some(value) => match value.as_u64() {
                Some(n) => Some(n),
                None => {
                    notices.push(warn(&key, file, "config_multiply_context_bad", "ignored"));
                    None
                }
            },
        };
        if window.is_none() && context_above.is_none() {
            notices.push(warn(&key, file, "config_multiply_empty", "dropped"));
            continue;
        }
        out.push(MultiplyRule {
            rate,
            window,
            context_above,
        });
    }
    out
}

// A field the table cannot work without: a missing or unusable one fails the entry.
fn required_u64(
    map: &Mapping,
    field: &str,
    key: &str,
    file: &str,
    notices: &mut Vec<ConfigNotice>,
) -> Option<u64> {
    if let Some(value) = map.get(field).and_then(Yaml::as_u64) {
        return Some(value);
    }
    notices.push(warn_args(
        key,
        file,
        "config_uint_bad",
        "entry skipped",
        json!({"field": field}),
    ));
    None
}
