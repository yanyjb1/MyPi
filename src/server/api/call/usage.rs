// `usage` — tokens per model, the cache-hit share, what it cost, and where the context stands: a session's bill is the union of stamped blocks, one lap, one stamp, nothing else counted.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::api::{Api, Refuse};
use crate::server::config::ResolvedModel;
use crate::server::storage::{Reader, TurnUsage, UsageStamp, contains_range_id, merge_ranges};

use super::estimate;

#[derive(Default)]
struct Tally {
    rounds: i64,
    prompt: i64,
    completion: i64,
    cached: i64,
    written: i64,
    weighted_input: f64,
    weighted_output: f64,
    weighted_cached: f64,
    weighted_written: f64,
}

impl Tally {
    fn add(&mut self, block: &UsageStamp, mult: f64) {
        let uncached = block.prompt.saturating_sub(block.cached);
        self.prompt += block.prompt;
        self.completion += block.completion;
        self.cached += block.cached;
        self.written += block.cache_write;
        self.weighted_input += uncached as f64 * mult;
        self.weighted_output += block.completion as f64 * mult;
        self.weighted_cached += block.cached as f64 * mult;
        self.weighted_written += block.cache_write as f64 * mult;
    }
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

#[derive(Default)]
pub(crate) struct Cache {
    inner: Mutex<HashMap<i64, CachedUsage>>,
}

#[derive(Clone, Copy, Default)]
struct Cursor {
    last_idx: i64,
    max_block: i64,
}

struct CachedUsage {
    struct_epoch: u64,
    usage_epoch: u64,
    tree_sessions: Vec<i64>,
    sub_sessions: Vec<i64>,
    branch_cursors: BTreeMap<i64, Cursor>,
    sub_cursors: BTreeMap<i64, Cursor>,
    seen_blocks: HashSet<i64>,
    seen_turns: HashSet<i64>,
    sub_seen_blocks: HashSet<i64>,
    sub_seen_turns: HashSet<i64>,
    groups: BTreeMap<String, Tally>,
    sub: BTreeMap<String, Tally>,
    active_max_stamp: Option<i64>,
    context: Option<u64>,
    estimated: bool,
    baseline: Option<u64>,
    prompt: i64,
    completion: i64,
    cached: i64,
    written: i64,
}

pub(crate) fn answer(api: &Api, session: i64) -> Result<Value, Refuse> {
    let (struct_epoch, usage_epoch) = api.writer().usage_epochs();
    let cfg = api.cfg();
    let mut cache = api
        .usage_cache()
        .inner
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let needs_rebuild = cache
        .get(&session)
        .is_none_or(|entry| entry.struct_epoch != struct_epoch);

    if needs_rebuild {
        let reader = api.reader()?;
        let rebuilt = rebuild(&reader, cfg, session, struct_epoch, usage_epoch)?;
        cache.insert(session, rebuilt);
    } else if let Some(entry) = cache.get_mut(&session)
        && entry.usage_epoch != usage_epoch
    {
        let reader = api.reader()?;
        advance(&reader, cfg, session, entry, usage_epoch)?;
    }

    let entry = cache
        .get(&session)
        .expect("usage cache entry was just populated");
    Ok(build_response(cfg, entry))
}

fn build_response(cfg: &crate::server::config::Config, entry: &CachedUsage) -> Value {
    let now = crate::platform::time::now_stamp();
    let fx = cfg
        .get_json("config.ui.tui.fx.usdCny")
        .ok()
        .and_then(|value| value.as_f64())
        .filter(|rate| *rate > 0.0)
        .unwrap_or(6.0);
    let total = entry.prompt + entry.completion;
    let (rows, cny, usd, _, multiplied) = price_groups(
        cfg,
        &entry.groups,
        total,
        fx,
        entry.context.unwrap_or(0),
        &now,
    );
    let sub_tokens: i64 = entry.sub.values().map(|t| t.prompt + t.completion).sum();
    let (sub_rows, sub_cny, sub_usd, sub_priced, _) =
        price_groups(cfg, &entry.sub, sub_tokens, fx, 0, &now);

    json!({
        "prompt_tokens": entry.prompt,
        "completion_tokens": entry.completion,
        "cached_tokens": entry.cached,
        "cache_write_tokens": entry.written,
        "total_tokens": total,
        "cache_hit_rate": share(entry.cached, total),
        "cny": cny,
        "usd": usd,
        "multiplied": multiplied,
        "context": entry.context,
        "estimated": entry.estimated,
        "baseline_prompt": entry.baseline,
        "groups": rows,
        "subagent_price": match sub_priced {
            true => json!({"cny": sub_cny, "usd": sub_usd}),
            false => Value::Null,
        },
        "subagent_groups": sub_rows,
    })
}

fn rebuild(
    reader: &Reader,
    cfg: &crate::server::config::Config,
    session: i64,
    struct_epoch: u64,
    usage_epoch: u64,
) -> Result<CachedUsage> {
    let turns = reader.turn_usages(session)?;
    let baseline = baseline_prompt(reader, session);

    let root = reader.tree_root(session)?;
    let tree_sessions = reader.tree_descendants(root)?;

    let mut extra_turns: BTreeMap<i64, Vec<TurnUsage>> = BTreeMap::new();
    let mut all_ranges: Vec<[i64; 2]> = Vec::new();
    for &branch_id in &tree_sessions {
        let slice: &[TurnUsage] = if branch_id == session {
            &turns
        } else {
            extra_turns
                .entry(branch_id)
                .or_insert(reader.turn_usages(branch_id)?)
        };
        for turn in slice {
            all_ranges.extend(turn.ranges.iter().copied().filter(|[lo, hi]| hi >= lo));
        }
    }
    let merged_ranges = merge_ranges(all_ranges);
    let tree_stamps = reader.usage_stamps(&merged_ranges)?;

    // Context estimation stays scoped to the active branch; spend and token totals aggregate the whole session tree without double-counting shared blocks.
    let mut stamps: Vec<estimate::Stamp> = Vec::new();
    let mut active_seen: HashSet<i64> = HashSet::new();
    let mut active_max_stamp: Option<i64> = None;
    for turn in &turns {
        if pair_of(turn).is_none() {
            continue;
        }
        for &span in &turn.ranges {
            if span[1] < span[0] {
                continue;
            }
            for block in stamps_in(&tree_stamps, span) {
                if !active_seen.insert(block.id) {
                    continue;
                }
                active_max_stamp = Some(active_max_stamp.map_or(block.id, |m| m.max(block.id)));
                stamps.push(estimate::Stamp {
                    at: block.id,
                    prompt: block.prompt as u64,
                    completion: block.completion as u64,
                });
            }
        }
    }
    // Stamps in block order: a compaction's borrowed rounds sit after the summary in the list but carry older blocks, and the cut is a block id.
    stamps.sort_by_key(|stamp| stamp.at);
    let (context, estimated) = estimate::context(&turns, &stamps, baseline);

    let mut groups: BTreeMap<String, Tally> = BTreeMap::new();
    let mut seen_blocks: HashSet<i64> = HashSet::new();
    let mut seen_turns: HashSet<i64> = HashSet::new();
    let mut branch_cursors: BTreeMap<i64, Cursor> = BTreeMap::new();
    for &branch_id in &tree_sessions {
        let slice = extra_turns
            .get(&branch_id)
            .map(Vec::as_slice)
            .unwrap_or(&turns);
        let mut cursor = Cursor::default();
        for turn in slice {
            cursor.last_idx = cursor.last_idx.max(turn.idx);
            for &span in &turn.ranges {
                if span[1] >= span[0] {
                    cursor.max_block = cursor.max_block.max(span[1]);
                }
            }
            // A round that recorded no model never asked: a compaction's borrowed round only re-lists intervals a kept round already billed, so counting it doubles their tokens.
            let Some((provider, model)) = pair_of(turn) else {
                continue;
            };
            let address = format!("{provider}:{model}");
            if seen_turns.insert(turn.turn_id) {
                groups.entry(address.clone()).or_default().rounds += 1;
            }
            for &span in &turn.ranges {
                if span[1] < span[0] {
                    continue;
                }
                for block in stamps_in(&tree_stamps, span) {
                    if !seen_blocks.insert(block.id) {
                        continue;
                    }
                    let mult = mult_of(cfg, &address, block);
                    groups.entry(address.clone()).or_default().add(block, mult);
                }
            }
        }
        branch_cursors.insert(branch_id, cursor);
    }

    let (sub_sessions, sub_cursors, sub_seen_blocks, sub_seen_turns, sub) =
        collect_subagents(reader, cfg, &merged_ranges)?;

    let (mut prompt, mut completion, mut cached, mut written) = (0i64, 0i64, 0i64, 0i64);
    for tally in groups.values() {
        prompt += tally.prompt;
        completion += tally.completion;
        cached += tally.cached;
        written += tally.written;
    }

    drop(extra_turns);
    drop(turns);
    drop(stamps);
    crate::platform::mem::reclaim();

    Ok(CachedUsage {
        struct_epoch,
        usage_epoch,
        tree_sessions,
        sub_sessions,
        branch_cursors,
        sub_cursors,
        seen_blocks,
        seen_turns,
        sub_seen_blocks,
        sub_seen_turns,
        groups,
        sub,
        active_max_stamp,
        context,
        estimated,
        baseline,
        prompt,
        completion,
        cached,
        written,
    })
}

fn advance(
    reader: &Reader,
    cfg: &crate::server::config::Config,
    session: i64,
    entry: &mut CachedUsage,
    usage_epoch: u64,
) -> Result<()> {
    for &branch_id in &entry.tree_sessions {
        let cursor = entry.branch_cursors.entry(branch_id).or_default();
        let turns = reader.turn_usages_from(branch_id, cursor.last_idx)?;
        let prev_max = cursor.max_block;
        let mut new_ranges = Vec::new();
        for turn in &turns {
            cursor.last_idx = cursor.last_idx.max(turn.idx);
            for &[lo, hi] in &turn.ranges {
                if hi >= lo {
                    cursor.max_block = cursor.max_block.max(hi);
                    let start = lo.max(prev_max + 1);
                    if hi >= start {
                        new_ranges.push([start, hi]);
                    }
                }
            }
        }
        let stamps = if new_ranges.is_empty() {
            Vec::new()
        } else {
            reader.usage_stamps(&merge_ranges(new_ranges))?
        };
        for turn in &turns {
            let Some((provider, model)) = pair_of(turn) else {
                continue;
            };
            let address = format!("{provider}:{model}");
            if entry.seen_turns.insert(turn.turn_id) {
                entry.groups.entry(address.clone()).or_default().rounds += 1;
            }
            for &span in &turn.ranges {
                if span[1] < span[0] {
                    continue;
                }
                for block in stamps_in(&stamps, span) {
                    if branch_id == session && entry.active_max_stamp.is_none_or(|m| block.id > m) {
                        entry.active_max_stamp = Some(block.id);
                        entry.context = Some(block.prompt.max(0) as u64);
                        entry.estimated = false;
                    }
                    if !entry.seen_blocks.insert(block.id) {
                        continue;
                    }
                    let mult = mult_of(cfg, &address, block);
                    entry
                        .groups
                        .entry(address.clone())
                        .or_default()
                        .add(block, mult);
                    entry.prompt += block.prompt;
                    entry.completion += block.completion;
                    entry.cached += block.cached;
                    entry.written += block.cache_write;
                }
            }
        }
    }

    for &child in &entry.sub_sessions {
        let cursor = entry.sub_cursors.entry(child).or_default();
        let turns = reader.turn_usages_from(child, cursor.last_idx)?;
        let prev_max = cursor.max_block;
        let mut new_ranges = Vec::new();
        for turn in &turns {
            cursor.last_idx = cursor.last_idx.max(turn.idx);
            for &[lo, hi] in &turn.ranges {
                if hi >= lo {
                    cursor.max_block = cursor.max_block.max(hi);
                    let start = lo.max(prev_max + 1);
                    if hi >= start {
                        new_ranges.push([start, hi]);
                    }
                }
            }
        }
        let stamps = if new_ranges.is_empty() {
            Vec::new()
        } else {
            reader.usage_stamps(&merge_ranges(new_ranges))?
        };
        for turn in &turns {
            let Some((provider, model)) = pair_of(turn) else {
                continue;
            };
            let address = format!("{provider}:{model}");
            if entry.sub_seen_turns.insert(turn.turn_id) {
                entry.sub.entry(address.clone()).or_default().rounds += 1;
            }
            for &span in &turn.ranges {
                if span[1] < span[0] {
                    continue;
                }
                for block in stamps_in(&stamps, span) {
                    if !entry.sub_seen_blocks.insert(block.id) {
                        continue;
                    }
                    let mult = mult_of(cfg, &address, block);
                    entry
                        .sub
                        .entry(address.clone())
                        .or_default()
                        .add(block, mult);
                }
            }
        }
    }

    entry.usage_epoch = usage_epoch;
    Ok(())
}

// Price one group map and sort its rows by descending token share.
fn price_groups(
    cfg: &crate::server::config::Config,
    groups: &BTreeMap<String, Tally>,
    total_tokens: i64,
    fx: f64,
    context: u64,
    now: &str,
) -> (Vec<Value>, f64, f64, bool, bool) {
    let mut rows = Vec::with_capacity(groups.len());
    let (mut cny, mut usd, mut priced, mut any_mult) = (0.0, 0.0, false, false);
    for (address, tally) in groups {
        let (provider, model) = address.split_once(':').unwrap_or(("", address));
        let resolved = cfg.model_by_id(address);
        let multiplied = resolved
            .as_ref()
            .is_some_and(|m| m.entry.is_multiplied(context, Some(now)));
        any_mult |= multiplied;
        let quote = resolved.as_ref().map(|m| quote(m, tally, fx));
        if let Some(quote) = &quote {
            priced = true;
            cny += quote.cny;
            usd += quote.usd;
        }
        rows.push(row_json(
            address,
            provider,
            model,
            tally,
            share(tally.prompt + tally.completion, total_tokens),
            quote.as_ref().map(price_json),
            multiplied,
        ));
    }
    by_share(&mut rows);
    (rows, cny, usd, priced, any_mult)
}

fn mult_of(cfg: &crate::server::config::Config, address: &str, block: &UsageStamp) -> f64 {
    let ctx = block.prompt.saturating_add(block.cache_write).max(0) as u64;
    cfg.model_by_id(address)
        .map(|resolved| resolved.entry.multiplier_at(ctx, block.ts.as_deref()))
        .unwrap_or(1.0)
}

// `(provider, model)` of a round row, when it asked at all.
fn pair_of(turn: &TurnUsage) -> Option<(&str, &str)> {
    Some((turn.provider.as_deref()?, turn.model.as_deref()?))
}

// Slice of sorted stamps falling within `[lo, hi]`.
fn stamps_in(stamps: &[UsageStamp], [lo, hi]: [i64; 2]) -> &[UsageStamp] {
    let start = stamps.partition_point(|s| s.id < lo);
    let end = start + stamps[start..].partition_point(|s| s.id <= hi);
    &stamps[start..end]
}

// Every session this conversation tree spawned, its bill added into the pools by model address.
fn collect_subagents(
    reader: &Reader,
    cfg: &crate::server::config::Config,
    tree_ranges: &[[i64; 2]],
) -> Result<(
    Vec<i64>,
    BTreeMap<i64, Cursor>,
    HashSet<i64>,
    HashSet<i64>,
    BTreeMap<String, Tally>,
)> {
    if tree_ranges.is_empty() {
        return Ok((
            Vec::new(),
            BTreeMap::new(),
            HashSet::new(),
            HashSet::new(),
            BTreeMap::new(),
        ));
    }
    let children: Vec<i64> = reader
        .anchored_sessions()?
        .into_iter()
        .filter_map(|(id, anchor)| contains_range_id(tree_ranges, anchor).then_some(id))
        .collect();
    if children.is_empty() {
        return Ok((
            Vec::new(),
            BTreeMap::new(),
            HashSet::new(),
            HashSet::new(),
            BTreeMap::new(),
        ));
    }
    let mut sub_sessions: Vec<i64> = Vec::new();
    let mut sub_cursors: BTreeMap<i64, Cursor> = BTreeMap::new();
    let mut out: BTreeMap<String, Tally> = BTreeMap::new();
    let mut seen_blocks: HashSet<i64> = HashSet::new();
    let mut seen_turns: HashSet<i64> = HashSet::new();
    let mut seen_children: HashSet<i64> = HashSet::new();
    for child in children {
        if !seen_children.insert(child) {
            continue;
        }
        sub_sessions.push(child);
        let turns = reader.turn_usages(child)?;
        let mut cursor = Cursor::default();
        let mut child_all = Vec::new();
        for turn in &turns {
            cursor.last_idx = cursor.last_idx.max(turn.idx);
            for &[lo, hi] in &turn.ranges {
                if hi >= lo {
                    cursor.max_block = cursor.max_block.max(hi);
                    child_all.push([lo, hi]);
                }
            }
        }
        let child_ranges = merge_ranges(child_all);
        let child_stamps = reader.usage_stamps(&child_ranges)?;
        for turn in &turns {
            // The same rule as the session's own bill: a round with no model is a borrowed one.
            let Some((provider, model)) = pair_of(turn) else {
                continue;
            };
            let address = format!("{provider}:{model}");
            if seen_turns.insert(turn.turn_id) {
                out.entry(address.clone()).or_default().rounds += 1;
            }
            for &span in &turn.ranges {
                if span[1] < span[0] {
                    continue;
                }
                for block in stamps_in(&child_stamps, span) {
                    if !seen_blocks.insert(block.id) {
                        continue;
                    }
                    let mult = mult_of(cfg, &address, block);
                    out.entry(address.clone()).or_default().add(block, mult);
                }
            }
        }
        sub_cursors.insert(child, cursor);
    }
    Ok((sub_sessions, sub_cursors, seen_blocks, seen_turns, out))
}

// One group's row: the shape both the session's bill and the subagents' pool carry.
fn row_json(
    address: &str,
    provider: &str,
    model: &str,
    tally: &Tally,
    share_of: f64,
    price: Option<Value>,
    multiplied: bool,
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
        "multiplied": multiplied,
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
    let per_million = |tokens: f64, price: f64| tokens / 1_000_000.0 * price;
    let cost = model.entry.cost;
    let input = per_million(tally.weighted_input, cost.input);
    let output = per_million(tally.weighted_output, cost.output);
    let read = per_million(tally.weighted_cached, cost.cache_read);
    let write = per_million(tally.weighted_written, cost.cache_write);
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
