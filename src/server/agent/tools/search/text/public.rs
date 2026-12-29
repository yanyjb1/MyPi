// Aggregated web search: fans out to every general-web HTTP source in parallel, deduplicates, ranks by consensus, and tags each hit with its sources.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};

use super::dispatch::Source;
use super::hit::TextHit;
use super::{baidu, bing, duckduckgo, exa, google, keenable, output};
use crate::platform::stop::Stop;

pub(super) const NAME: &str = "HTTP:public";

// Priority order breaks ties after consensus count and best per-engine rank.
const ENGINES: &[&dyn Source] = &[
    &bing::Bing,
    &google::Google,
    &duckduckgo::DuckDuckGo,
    &exa::Exa,
    &keenable::Keenable,
    &baidu::Baidu,
];

// After this deadline, return as soon as at least one engine delivered hits.
const SOFT_DEADLINE: Duration = Duration::from_secs(5);
// Hard cap so one hung host never stalls the whole tool call.
const HARD_DEADLINE: Duration = Duration::from_secs(20);

struct Merged {
    hit: TextHit,
    best_rank: usize,
    first_order: usize,
}

pub(super) fn run(query: &str, limit: usize, caller_stop: &Arc<Stop>) -> Result<String> {
    let child_stop = Stop::new();
    let child_hook_target = child_stop.clone();
    let _link = caller_stop.on_stop(move || child_hook_target.set());

    let total = ENGINES.len();
    let mut results: Vec<Option<Result<Vec<TextHit>>>> = (0..total).map(|_| None).collect();

    let (tx, rx) = mpsc::channel::<(usize, Result<Vec<TextHit>>)>();
    let start = Instant::now();

    std::thread::scope(|scope| {
        for (index, engine) in ENGINES.iter().enumerate() {
            let tx = tx.clone();
            let stop = child_stop.clone();
            let engine = *engine;
            scope.spawn(move || {
                let res = engine.search(query, limit, &stop);
                let _ = tx.send((index, res));
            });
        }
        drop(tx);

        let mut received = 0usize;
        let mut any_hits = false;
        while received < total {
            if caller_stop.is_stopped() {
                break;
            }
            let elapsed = start.elapsed();
            if elapsed >= HARD_DEADLINE || (any_hits && elapsed >= SOFT_DEADLINE) {
                break;
            }
            let wait = if any_hits {
                SOFT_DEADLINE.saturating_sub(elapsed)
            } else {
                HARD_DEADLINE.saturating_sub(elapsed)
            };
            match rx.recv_timeout(wait) {
                Ok((index, res)) => {
                    if let Ok(hits) = &res
                        && !hits.is_empty()
                    {
                        any_hits = true;
                    }
                    results[index] = Some(res);
                    received += 1;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if any_hits || start.elapsed() >= HARD_DEADLINE {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        // Cut sockets for any engines still in flight before scope waits for them to join.
        child_stop.set();
    });

    if caller_stop.is_stopped() {
        return Err(anyhow!("search interrupted"));
    }

    let mut ok_names = Vec::new();
    let mut failed_names = Vec::new();
    let mut merged: HashMap<String, Merged> = HashMap::new();

    for (index, engine) in ENGINES.iter().enumerate() {
        let label = short_name(engine.name());
        match results[index].take() {
            Some(Ok(hits)) => {
                ok_names.push(label);
                merge(&mut merged, label, hits);
            }
            Some(Err(_)) | None => failed_names.push(label),
        }
    }

    if merged.is_empty() && ok_names.is_empty() {
        return Err(anyhow!(
            "all public search sources failed ({})",
            failed_names.join(", ")
        ));
    }

    let mut ranked: Vec<Merged> = merged.into_values().collect();
    ranked.sort_by(|a, b| {
        b.hit
            .via
            .len()
            .cmp(&a.hit.via.len())
            .then_with(|| a.best_rank.cmp(&b.best_rank))
            .then_with(|| a.first_order.cmp(&b.first_order))
    });
    let hits: Vec<TextHit> = ranked.into_iter().take(limit).map(|m| m.hit).collect();

    let mut notes = Vec::new();
    if !ok_names.is_empty() {
        notes.push(format!("ok: {}", ok_names.join(", ")));
    }
    if !failed_names.is_empty() {
        notes.push(format!("skipped: {}", failed_names.join(", ")));
    }
    let note = (!notes.is_empty()).then(|| notes.join("; "));
    Ok(output::render_with_note(NAME, &hits, note.as_deref()))
}

fn short_name(name: &'static str) -> &'static str {
    name.strip_prefix("HTTP:").unwrap_or(name)
}

fn merge(merged: &mut HashMap<String, Merged>, label: &'static str, hits: Vec<TextHit>) {
    for (rank, mut hit) in hits.into_iter().enumerate() {
        let key = dedup_key(&hit.url);
        let next_order = merged.len();
        match merged.get_mut(&key) {
            None => {
                hit.via.push(label);
                merged.insert(
                    key,
                    Merged {
                        hit,
                        best_rank: rank,
                        first_order: next_order,
                    },
                );
            }
            Some(existing) => {
                if !existing.hit.via.contains(&label) {
                    existing.hit.via.push(label);
                }
                if rank < existing.best_rank {
                    existing.best_rank = rank;
                    existing.hit.title = hit.title;
                    existing.hit.url = hit.url;
                }
                if hit.snippet.len() > existing.hit.snippet.len() {
                    existing.hit.snippet = hit.snippet;
                }
            }
        }
    }
}

// Lowercased host without leading `www.`, path without trailing `/`, query kept, fragment dropped.
fn dedup_key(raw: &str) -> String {
    let without_frag = raw.split('#').next().unwrap_or(raw);
    let Some((_, rest)) = without_frag.split_once("://") else {
        return without_frag.to_string();
    };
    let (authority, tail) = match rest.find(['/', '?']) {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    let host = authority
        .split(':')
        .next()
        .unwrap_or(authority)
        .to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let (path, query) = match tail.find('?') {
        Some(at) => (&tail[..at], &tail[at..]),
        None => (tail, ""),
    };
    let path = if path.len() > 1 {
        path.strip_suffix('/').unwrap_or(path)
    } else {
        path
    };
    format!("{host}{path}{query}")
}
