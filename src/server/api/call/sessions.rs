// `sessions` — the resume list: one entry per root session tree, pointing at the most recently active branch.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use serde_json::{Value, json};

use crate::server::api::{Api, Refuse};
use crate::server::storage::Reader;
use crate::server::storage::query::{Cond, Query, Sheet, Val};

pub(crate) fn answer(api: &Api, under: Option<&str>) -> Result<Value, Refuse> {
    let reader = api.reader()?;
    let walked = match under {
        Some(dir) => Some(dirs(&reader, dir)?),
        None => None,
    };
    let all: Vec<Value> = reader
        .sessions_with_stats()?
        .into_iter()
        .filter(|row| !row["anchor"].is_i64())
        .collect();

    let parents: HashMap<i64, Option<i64>> = all
        .iter()
        .filter_map(|row| Some((row["id"].as_i64()?, row["parent"].as_i64())))
        .collect();

    let mut groups: HashMap<i64, Vec<Value>> = HashMap::new();
    for row in all {
        let Some(id) = row["id"].as_i64() else {
            continue;
        };
        let root = root_of(id, &parents);
        groups.entry(root).or_default().push(row);
    }

    let mut rows = Vec::new();
    for (root_id, members) in groups {
        if let Some(dir) = under {
            let matches = members.iter().any(|row| {
                let here = row["cwd"].as_str() == Some(dir);
                let before = row["id"]
                    .as_i64()
                    .is_some_and(|id| walked.as_ref().is_some_and(|set| set.contains(&id)));
                here || before
            });
            if !matches {
                continue;
            }
        }

        let Some(root_row) = members
            .iter()
            .find(|row| row["id"].as_i64() == Some(root_id))
            .cloned()
        else {
            continue;
        };

        let branch_count = members.len() as i64;
        let mut active_id = root_id;
        let mut best_ts: Option<String> = None;
        let mut best_key = String::new();
        for member in &members {
            let Some(mid) = member["id"].as_i64() else {
                continue;
            };
            let ts = member["last_ts"].as_str().map(str::to_string);
            let key = ts
                .as_deref()
                .or_else(|| member["started_at"].as_str())
                .unwrap_or("")
                .to_string();
            if key > best_key || (key == best_key && mid > active_id) {
                best_key = key;
                best_ts = ts.or_else(|| member["started_at"].as_str().map(str::to_string));
                active_id = mid;
            }
        }

        let mut out = root_row;
        if let Value::Object(map) = &mut out {
            map.insert("active_session".to_string(), json!(active_id));
            map.insert("branches".to_string(), json!(branch_count));
            if let Some(ts) = best_ts {
                map.insert("last_ts".to_string(), json!(ts));
            }
        }
        rows.push((best_key, root_id, out));
    }

    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let rows: Vec<Value> = rows.into_iter().map(|(_, _, row)| row).collect();
    crate::platform::mem::reclaim();
    Ok(json!({"rows": rows}))
}

fn root_of(id: i64, parents: &HashMap<i64, Option<i64>>) -> i64 {
    let mut current = id;
    let mut seen = HashSet::new();
    seen.insert(current);
    while let Some(Some(parent)) = parents.get(&current) {
        if !parents.contains_key(parent) || !seen.insert(*parent) {
            break;
        }
        current = *parent;
    }
    current
}

// The sessions that ever ran a turn in that directory.
fn dirs(reader: &Reader, dir: &str) -> Result<HashSet<i64>> {
    let rows = reader.query(
        &Query::new(Sheet::Cwds)
            .columns(&["session_id"])
            .filter(vec![Cond::Eq("cwd", Val::Text(dir.to_string()))]),
    )?;
    Ok(rows
        .iter()
        .filter_map(|row| row["session_id"].as_i64())
        .collect())
}

// The figures a list row draws: the first user message, the transcript's size, the time of the last block, and how many rounds it holds.
pub(crate) struct Stats {
    pub(crate) first_user: Option<String>,
    pub(crate) bytes: i64,
    pub(crate) last_ts: Option<String>,
    pub(crate) rounds: i64,
}

// One session's figures, read from the stats cache.
pub(crate) fn stats(reader: &Reader, session: i64) -> Result<Stats, Refuse> {
    let (first_user, bytes, last_ts, rounds, _memos) = reader.session_stats(session)?;
    Ok(Stats {
        first_user,
        bytes,
        last_ts,
        rounds,
    })
}
