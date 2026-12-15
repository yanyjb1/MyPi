// `usage` — tokens per model, the cache-hit share, what it cost, and where the context stands: a session's bill is the union of stamped blocks, one lap, one stamp, nothing else counted.

use std::collections::{BTreeMap, HashSet};

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::api::{Api, Refuse};
use crate::server::config::ResolvedModel;
use crate::server::storage::{Reader, UsageStamp};

use super::estimate;

#[derive(Default)]
struct Tally {
    rounds: i64,
    prompt: i64,
    completion: i64,
    cached: i64,
    written: i64,
}

// One group's bill, in the model's own currency and in both display currencies.
struct Quote {
    input: f64,
    output: f64,
    cache_read: f64,
    cache_write: f64,
    total: f64,
    cny: f64,
    usd: f64,
    currency: &'static str,
}

pub(crate) fn answer(api: &Api, session: i64) -> Result<Value, Refuse> {
    let reader = api.reader()?;
    let turns = reader.turns(session)?;
    // The list names the rounds; the round rows carry the intervals and how each ended. The estimate needs both, so it reads the joined view rather than the bare list.
    let list = reader.list(session)?;
    let rounds: BTreeMap<i64, &Value> = turns
        .iter()
        .filter_map(|turn| Some((turn["turn_id"].as_i64()?, turn)))
        .collect();
    let ordered: Vec<Value> = list
        .iter()
        .filter_map(|row| {
            let turn = row["turn_id"].as_i64()?;
            let round = rounds.get(&turn)?;
            Some(json!({
                "turn_id": turn,
                "is_compaction": row["is_compaction"].clone(),
                "ranges": round["ranges"].clone(),
                "stop_reason": round["stop_reason"].clone(),
            }))
        })
        .collect();
    let baseline = baseline_prompt(&reader, session);

    let root = reader.tree_root(session)?;
    let tree_sessions = reader.tree_descendants(root)?;

    // Collect every branch's turns once so both usage aggregation and subagent lookup share the same merged intervals.
    let mut extra_turns: BTreeMap<i64, Vec<Value>> = BTreeMap::new();
    let mut all_ranges: Vec<[i64; 2]> = Vec::new();
    for &branch_id in &tree_sessions {
        let slice: &[Value] = if branch_id == session {
            &turns
        } else {
            extra_turns.entry(branch_id).or_insert(reader.turns(branch_id)?)
        };
        for (_, span) in spans(slice) {
            all_ranges.push(span);
        }
    }
    let merged_ranges = merge_ranges(all_ranges);
    let tree_stamps = reader.usage_stamps(&merged_ranges)?;

    // Context estimation stays scoped to the active branch; spend and token totals aggregate the whole session tree without double-counting shared blocks.
    let mut stamps: Vec<estimate::Stamp> = Vec::new();
    let mut active_seen: HashSet<i64> = HashSet::new();
    for (turn, span) in spans(&turns) {
        if pair_of(turn).is_none() {
            continue;
        }
        for block in stamps_in(&tree_stamps, span) {
            if !active_seen.insert(block.id) {
                continue;
            }
            stamps.push(estimate::Stamp {
                at: block.id,
                prompt: block.prompt as u64,
                completion: block.completion as u64,
            });
        }
    }
    // Stamps in block order: a compaction's borrowed rounds sit after the summary in the list but carry older blocks, and the cut is a block id.
    stamps.sort_by_key(|stamp| stamp.at);

    let mut groups: BTreeMap<String, Tally> = BTreeMap::new();
    let mut seen_blocks: HashSet<i64> = HashSet::new();
    let mut seen_turns: HashSet<(String, String)> = HashSet::new();
    for &branch_id in &tree_sessions {
        let slice = extra_turns
            .get(&branch_id)
            .map(Vec::as_slice)
            .unwrap_or(&turns);
        for turn in slice {
            let Some((provider, model)) = pair_of(turn) else {
                continue;
            };
            let address = format!("{provider}:{model}");
            let key = (address.clone(), turn["ranges"].to_string());
            if seen_turns.insert(key) {
                groups.entry(address).or_default().rounds += 1;
            }
        }
        for (turn, span) in spans(slice) {
            // A round that recorded no model never asked: a compaction's borrowed round only re-lists intervals a kept round already billed, so counting it doubles their tokens.
            let Some((provider, model)) = pair_of(turn) else {
                continue;
            };
            let address = format!("{provider}:{model}");
            for block in stamps_in(&tree_stamps, span) {
                if !seen_blocks.insert(block.id) {
                    continue;
                }
                let tally = groups.entry(address.clone()).or_default();
                tally.prompt += block.prompt;
                tally.completion += block.completion;
                tally.cached += block.cached;
                tally.written += block.cache_write;
            }
        }
    }

    // The subagents: one pool, the sessions this conversation tree spawned, each billed at its own model.
    let sub = collect_subagents(&reader, &merged_ranges)?;

    let cfg = api.cfg();
    let fx = cfg
        .get_json("config.ui.tui.fx.usdCny", None)
        .ok()
        .and_then(|value| value.as_f64())
        .filter(|rate| *rate > 0.0)
        .unwrap_or(6.0);

    let mut prompt = 0i64;
    let mut completion = 0i64;
    let mut cached = 0i64;
    let mut written = 0i64;
    let mut cny = 0.0;
    let mut usd = 0.0;
    for tally in groups.values() {
        prompt += tally.prompt;
        completion += tally.completion;
        cached += tally.cached;
        written += tally.written;
    }
    let total = prompt + completion;
    let mut rows: Vec<Value> = Vec::with_capacity(groups.len());
    for (address, tally) in &groups {
        let (provider, model) = address.split_once(':').unwrap_or(("", address));
        let quote = cfg
            .model_by_id(address)
            .map(|resolved| quote(&resolved, tally, fx));
        if let Some(quote) = &quote {
            cny += quote.cny;
            usd += quote.usd;
        }
        rows.push(row_json(
            address,
            provider,
            model,
            tally,
            share(tally.prompt + tally.completion, total),
            quote.as_ref().map(price_json),
        ));
    }
    by_share(&mut rows);

    // The subagents' pool: tokens summed straight, money only where a price entry exists.
    let mut sub_cny = 0.0;
    let mut sub_usd = 0.0;
    let mut sub_priced = false;
    let mut sub_tokens = 0i64;
    for tally in sub.values() {
        sub_tokens += tally.prompt + tally.completion;
    }
    let mut sub_rows: Vec<Value> = Vec::with_capacity(sub.len());
    for (address, tally) in &sub {
        let (provider, model) = address.split_once(':').unwrap_or(("", address));
        let quote = cfg
            .model_by_id(address)
            .map(|resolved| quote(&resolved, tally, fx));
        if let Some(quote) = &quote {
            sub_priced = true;
            sub_cny += quote.cny;
            sub_usd += quote.usd;
        }
        sub_rows.push(row_json(
            address,
            provider,
            model,
            tally,
            share(tally.prompt + tally.completion, sub_tokens),
            quote.as_ref().map(price_json),
        ));
    }
    by_share(&mut sub_rows);

    let (context, estimated) = estimate::context(&ordered, &stamps, baseline);
    drop(turns);
    drop(list);
    drop(ordered);
    drop(stamps);
    crate::platform::mem::reclaim();

    Ok(json!({
        "prompt_tokens": prompt,
        "completion_tokens": completion,
        "cached_tokens": cached,
        "cache_write_tokens": written,
        "total_tokens": total,
        "cache_hit_rate": share(cached, total),
        "cny": cny,
        "usd": usd,
        "context": context,
        "estimated": estimated,
        "baseline_prompt": baseline,
        "groups": rows,
        "subagent_price": match sub_priced {
            true => json!({"cny": sub_cny, "usd": sub_usd}),
            false => Value::Null,
        },
        "subagent_groups": sub_rows,
    }))
}

// `(provider, model)` of a round row, when it asked at all.
fn pair_of(turn: &Value) -> Option<(&str, &str)> {
    Some((turn["provider"].as_str()?, turn["model"].as_str()?))
}

// Every round's block intervals, paired with its row, in turn order.
fn spans(turns: &[Value]) -> Vec<(&Value, [i64; 2])> {
    let mut out = Vec::new();
    for turn in turns {
        let Some(items) = turn["ranges"].as_array() else {
            continue;
        };
        for item in items {
            let Some(pair) = item.as_array() else {
                continue;
            };
            let (Some(lo), Some(hi)) = (
                pair.first().and_then(Value::as_i64),
                pair.get(1).and_then(Value::as_i64),
            ) else {
                continue;
            };
            if hi >= lo {
                out.push((turn, [lo, hi]));
            }
        }
    }
    out
}

// Merge overlapping or adjacent closed intervals into sorted disjoint ranges.
fn merge_ranges(mut ranges: Vec<[i64; 2]>) -> Vec<[i64; 2]> {
    ranges.retain(|[lo, hi]| hi >= lo);
    ranges.sort_unstable_by_key(|[lo, hi]| (*lo, *hi));
    let mut out: Vec<[i64; 2]> = Vec::with_capacity(ranges.len());
    for [lo, hi] in ranges {
        if let Some(last) = out.last_mut()
            && lo <= last[1].saturating_add(1)
        {
            last[1] = last[1].max(hi);
        } else {
            out.push([lo, hi]);
        }
    }
    out
}

// Whether a sorted disjoint interval list contains `id`.
fn contains_id(ranges: &[[i64; 2]], id: i64) -> bool {
    let idx = ranges.partition_point(|[lo, _]| *lo <= id);
    idx > 0 && id <= ranges[idx - 1][1]
}

// Slice of sorted stamps falling within `[lo, hi]`.
fn stamps_in(stamps: &[UsageStamp], [lo, hi]: [i64; 2]) -> &[UsageStamp] {
    let start = stamps.partition_point(|s| s.id < lo);
    let end = start + stamps[start..].partition_point(|s| s.id <= hi);
    &stamps[start..end]
}

// Every session this conversation tree spawned, its bill added into the pools by model address.
fn collect_subagents(reader: &Reader, tree_ranges: &[[i64; 2]]) -> Result<BTreeMap<String, Tally>> {
    if tree_ranges.is_empty() {
        return Ok(BTreeMap::new());
    }
    let children: Vec<i64> = reader
        .anchored_sessions()?
        .into_iter()
        .filter_map(|(id, anchor)| contains_id(tree_ranges, anchor).then_some(id))
        .collect();
    if children.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut out: BTreeMap<String, Tally> = BTreeMap::new();
    let mut seen_blocks: HashSet<i64> = HashSet::new();
    let mut seen_children: HashSet<i64> = HashSet::new();
    for child in children {
        if !seen_children.insert(child) {
            continue;
        }
        let turns = reader.turns(child)?;
        for turn in &turns {
            if let Some((provider, model)) = pair_of(turn) {
                out.entry(format!("{provider}:{model}")).or_default().rounds += 1;
            }
        }
        let child_spans = spans(&turns);
        let child_ranges = merge_ranges(child_spans.iter().map(|(_, span)| *span).collect());
        let child_stamps = reader.usage_stamps(&child_ranges)?;
        for (turn, span) in child_spans {
            // The same rule as the session's own bill: a round with no model is a borrowed one.
            let Some((provider, model)) = pair_of(turn) else {
                continue;
            };
            let address = format!("{provider}:{model}");
            for block in stamps_in(&child_stamps, span) {
                if !seen_blocks.insert(block.id) {
                    continue;
                }
                let tally = out.entry(address.clone()).or_default();
                tally.prompt += block.prompt;
                tally.completion += block.completion;
                tally.cached += block.cached;
                tally.written += block.cache_write;
            }
        }
    }
    Ok(out)
}

// One group's row: the shape both the session's bill and the subagents' pool carry.
fn row_json(
    address: &str,
    provider: &str,
    model: &str,
    tally: &Tally,
    share_of: f64,
    price: Option<Value>,
) -> Value {
    json!({
        "address": address,
        "provider": provider,
        "model": model,
        "rounds": tally.rounds,
        "prompt_tokens": tally.prompt,
        "completion_tokens": tally.completion,
        "cached_tokens": tally.cached,
        "cache_write_tokens": tally.written,
        "share": share_of,
        "price": price,
    })
}

// One quote as the answer carries it.
fn price_json(quote: &Quote) -> Value {
    json!({
        "currency": quote.currency,
        "input": quote.input,
        "output": quote.output,
        "cache_read": quote.cache_read,
        "cache_write": quote.cache_write,
        "total": quote.total,
        "cny": quote.cny,
        "usd": quote.usd,
    })
}

// Rows by their share, greatest first.
fn by_share(rows: &mut [Value]) {
    rows.sort_by(|left, right| {
        let share = |row: &Value| row["share"].as_f64().unwrap_or(0.0);
        share(right)
            .partial_cmp(&share(left))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}
// The smallest context this session's request archive ever carried; `None` until one is known.
pub(crate) fn baseline_prompt(reader: &Reader, session: i64) -> Option<u64> {
    let meta = reader.session(session).ok()??["meta"].as_i64()?;
    reader.request(meta).ok()??["baseline_prompt"].as_u64()
}

// What one group cost, in the model's own currency and in both display currencies.
fn quote(model: &ResolvedModel, tally: &Tally, fx: f64) -> Quote {
    let per_million = |tokens: i64, price: f64| tokens as f64 / 1_000_000.0 * price;
    let cost = model.entry.cost;
    let uncached = tally.prompt.saturating_sub(tally.cached);
    let input = per_million(uncached, cost.input);
    let output = per_million(tally.completion, cost.output);
    let read = per_million(tally.cached, cost.cache_read);
    let write = per_million(tally.written, cost.cache_write);
    let total = input + output + read + write;
    let (cny, usd) = match model.entry.currency {
        crate::server::config::Currency::CNY => (total, total / fx),
        crate::server::config::Currency::USD => (total * fx, total),
    };
    Quote {
        input,
        output,
        cache_read: read,
        cache_write: write,
        total,
        cny,
        usd,
        currency: model.entry.currency.as_str(),
    }
}

fn share(part: i64, whole: i64) -> f64 {
    if whole <= 0 {
        return 0.0;
    }
    part as f64 / whole as f64
}
