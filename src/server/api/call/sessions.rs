// `sessions` — the resume list: main sessions only, newest first, plus what a row draws.

use std::collections::HashSet;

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
    let mut rows = Vec::new();
    for row in reader.sessions()? {
        if row["anchor"].is_i64() {
            continue;
        }
        if let Some(dir) = under {
            let here = row["cwd"].as_str() == Some(dir);
            let before = match row.get("id").and_then(Value::as_i64) {
                Some(id) => walked.as_ref().is_some_and(|set| set.contains(&id)),
                None => false,
            };
            if !here && !before {
                continue;
            }
        }
        rows.push(extras(&reader, row)?);
    }
    rows.reverse();
    crate::platform::mem::reclaim();
    Ok(json!({"rows": rows}))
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

// The figures a list row draws: the first user message, the transcript's size, the time of the last block, how many rounds it holds, and how many memos.
pub(crate) struct Stats {
    pub(crate) first_user: Option<String>,
    pub(crate) bytes: i64,
    pub(crate) last_ts: Option<String>,
    pub(crate) rounds: i64,
    pub(crate) memos: i64,
}

// Besides the session's own columns, a row carries what a list draws.
fn extras(reader: &Reader, row: Value) -> Result<Value, Refuse> {
    let Some(session) = row.get("id").and_then(Value::as_i64) else {
        return Ok(row);
    };
    let stats = stats(reader, session)?;
    match row {
        Value::Object(mut map) => {
            map.insert("first_user".to_string(), json!(stats.first_user));
            map.insert("bytes".to_string(), json!(stats.bytes));
            map.insert("last_ts".to_string(), json!(stats.last_ts));
            map.insert("rounds".to_string(), json!(stats.rounds));
            map.insert("memos".to_string(), json!(stats.memos));
            Ok(Value::Object(map))
        }
        other => Ok(other),
    }
}

// How much of the first user message a list row carries: enough for a title, no more.
const PREVIEW: usize = 20;

// One session's figures, read from its own listed rounds.
pub(crate) fn stats(reader: &Reader, session: i64) -> Result<Stats, Refuse> {
    let ranges = reader.ranges(session)?;
    let (first_user, bytes, last_ts, rounds, memos) = reader.session_stats(session, &ranges)?;
    Ok(Stats {
        first_user: first_user.map(|text| text.chars().take(PREVIEW).collect()),
        bytes,
        last_ts,
        rounds,
        memos,
    })
}
