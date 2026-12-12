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
    for row in reader.sessions_with_stats()? {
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
        rows.push(row);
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
