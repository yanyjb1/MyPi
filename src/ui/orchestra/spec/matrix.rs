// Cartesian expansion of `matrix` x `repeat` and `{{key}}` placeholder substitution on raw YAML.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use serde_yaml::{Mapping, Value};

// One concrete experiment branch after matrix x repeat expansion.
#[derive(Debug, Clone)]
pub(crate) struct ExpandedBranch {
    pub branch_id: String,
    pub repeat_index: usize,
    pub seed: u64,
    pub params: BTreeMap<String, serde_json::Value>,
    pub doc: Value,
}

// Expand a raw orchestrator YAML document into one or more concrete branch documents.
pub(crate) fn expand(raw: &Value) -> Result<Vec<ExpandedBranch>> {
    let map = raw
        .as_mapping()
        .context("orchestrator root must be a YAML mapping")?;
    let repeat = parse_repeat(map)?;
    let combos = cartesian(parse_matrix(map)?)?;

    // Strip `matrix` and `repeat` before substituting so expanded specs stay lean.
    let mut base = map.clone();
    base.remove(Value::String("matrix".to_string()));
    base.remove(Value::String("repeat".to_string()));
    let base_val = Value::Mapping(base);

    let total_combos = combos.len();
    let mut out = Vec::with_capacity(total_combos * repeat);
    for (ci, combo) in combos.into_iter().enumerate() {
        let json_params = combo
            .iter()
            .map(|(k, v)| Ok((k.clone(), serde_json::to_value(v)?)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        let substituted = substitute(&base_val, &combo);
        for r in 0..repeat {
            let branch_id = if total_combos == 1 && repeat == 1 {
                "b0".to_string()
            } else if repeat == 1 {
                format!("b{ci:03}")
            } else if total_combos == 1 {
                format!("r{r:02}")
            } else {
                format!("b{ci:03}-r{r:02}")
            };
            let seed = match combo.get("seed") {
                Some(value) => value
                    .as_u64()
                    .context("`matrix.seed` entries must be non-negative integers")?,
                None => seed_for_repeat(r),
            };
            out.push(ExpandedBranch {
                branch_id,
                repeat_index: r,
                seed,
                params: json_params.clone(),
                doc: substituted.clone(),
            });
        }
    }
    Ok(out)
}

// Fallback nonzero seed derived from repeat index when the matrix does not supply `seed`.
pub(crate) fn seed_for_repeat(repeat_index: usize) -> u64 {
    let mut z = (repeat_index as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn parse_repeat(map: &Mapping) -> Result<usize> {
    let Some(val) = map.get(Value::String("repeat".to_string())) else {
        return Ok(1);
    };
    let n = val
        .as_u64()
        .context("`repeat` must be a positive integer")?;
    if n == 0 {
        bail!("`repeat` must be at least 1");
    }
    Ok(n as usize)
}

fn parse_matrix(map: &Mapping) -> Result<BTreeMap<String, Vec<Value>>> {
    let Some(val) = map.get(Value::String("matrix".to_string())) else {
        return Ok(BTreeMap::new());
    };
    if val.is_null() {
        return Ok(BTreeMap::new());
    }
    let m = val
        .as_mapping()
        .context("`matrix` must be a YAML mapping of key -> list")?;
    let mut axes = BTreeMap::new();
    for (k, v) in m {
        let key = k
            .as_str()
            .context("`matrix` keys must be strings")?
            .to_string();
        let items = v
            .as_sequence()
            .with_context(|| format!("`matrix.{key}` must be a non-empty list"))?;
        if items.is_empty() {
            bail!("`matrix.{key}` cannot be empty");
        }
        axes.insert(key, items.clone());
    }
    Ok(axes)
}

fn cartesian(axes: BTreeMap<String, Vec<Value>>) -> Result<Vec<BTreeMap<String, Value>>> {
    let mut acc = vec![BTreeMap::new()];
    for (key, values) in axes {
        let mut next = Vec::with_capacity(acc.len() * values.len());
        for prefix in &acc {
            for v in &values {
                let mut item = prefix.clone();
                item.insert(key.clone(), v.clone());
                next.push(item);
            }
        }
        acc = next;
    }
    Ok(acc)
}

// Replace `{{key}}` across a YAML tree; exact-value placeholders preserve the original YAML type.
fn substitute(value: &Value, params: &BTreeMap<String, Value>) -> Value {
    if params.is_empty() {
        return value.clone();
    }
    match value {
        Value::String(text) => substitute_string(text, params),
        Value::Sequence(items) => {
            Value::Sequence(items.iter().map(|v| substitute(v, params)).collect())
        }
        Value::Mapping(map) => {
            let mut out = Mapping::with_capacity(map.len());
            for (k, v) in map {
                out.insert(k.clone(), substitute(v, params));
            }
            Value::Mapping(out)
        }
        other => other.clone(),
    }
}

fn substitute_string(text: &str, params: &BTreeMap<String, Value>) -> Value {
    if let Some(inner) = text.strip_prefix("{{").and_then(|s| s.strip_suffix("}}"))
        && !inner.contains("{{")
        && !inner.contains("}}")
        && let Some(exact) = params.get(inner)
    {
        return exact.clone();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let Some(close) = after.find("}}") else {
            out.push_str(&rest[open..]);
            return Value::String(out);
        };
        let key = &after[..close];
        if let Some(val) = params.get(key) {
            out.push_str(&scalar_to_string(val));
        } else {
            out.push_str("{{");
            out.push_str(key);
            out.push_str("}}");
        }
        rest = &after[close + 2..];
    }
    out.push_str(rest);
    Value::String(out)
}

fn scalar_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .trim()
            .to_string(),
    }
}
