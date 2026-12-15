// Builds and refreshes the per-session stats cache the resume list reads instead of the block table.

use anyhow::Result;
use rusqlite::{OptionalExtension, Transaction};

use super::shared;

// How much of the first user message the cache keeps; the list truncates further on its own.
pub(crate) const PREVIEW: usize = 64;

// Incremental O(1) update for normal append writes, avoiding full-history rescans on every block.
pub(crate) fn apply_delta(
    tx: &Transaction<'_>,
    session: i64,
    first_user: Option<&str>,
    delta_bytes: i64,
    last_ts: Option<&str>,
    delta_rounds: i64,
) -> Result<()> {
    tx.prepare_cached(
        "INSERT INTO session_stats (session_id, first_user, bytes, last_ts, rounds, memos)
         VALUES (?1, ?2, ?3, ?4, ?5, 0)
         ON CONFLICT(session_id) DO UPDATE SET
             first_user = COALESCE(session_stats.first_user, excluded.first_user),
             bytes      = session_stats.bytes + excluded.bytes,
             last_ts    = COALESCE(excluded.last_ts, session_stats.last_ts),
             rounds     = session_stats.rounds + excluded.rounds",
    )?
    .execute(rusqlite::params![
        session,
        first_user,
        delta_bytes,
        last_ts,
        delta_rounds,
    ])?;
    Ok(())
}

pub(crate) fn rebuild(tx: &Transaction<'_>, session: i64) -> Result<()> {
    let rounds: i64 = tx
        .prepare_cached("SELECT COUNT(*) FROM session_turns WHERE session_id = ?1")?
        .query_row([session], |r| r.get(0))?;
    let ranges = merge(shared::session_blocks(tx, session)?);
    if ranges.is_empty() {
        return put(tx, session, None, 0, None, rounds, 0);
    }

    // One interval join over the merged ranges: they are disjoint, so no block counts twice.
    let mut values = String::new();
    let mut params: Vec<rusqlite::types::Value> = Vec::with_capacity(ranges.len() * 2);
    for (at, [lo, hi]) in ranges.iter().enumerate() {
        if at > 0 {
            values.push(',');
        }
        values.push_str(&format!("(?{}, ?{})", at * 2 + 1, at * 2 + 2));
        params.push(rusqlite::types::Value::Integer(*lo));
        params.push(rusqlite::types::Value::Integer(*hi));
    }
    let cte = format!("WITH r(lo, hi) AS (VALUES {values}) ");

    // Byte volume: three body columns per block, summed as UTF-8 byte lengths on the SQL side.
    let bytes: i64 = tx
        .prepare_cached(&format!(
            "{cte}SELECT COALESCE(SUM(COALESCE(LENGTH(CAST(b.content AS BLOB)),0)+COALESCE(LENGTH(CAST(b.text AS BLOB)),0)+COALESCE(LENGTH(CAST(b.result AS BLOB)),0)),0)
               FROM blocks b JOIN r ON b.block_id BETWEEN r.lo AND r.hi"
        ))?
        .query_row(rusqlite::params_from_iter(params.iter()), |r| r.get(0))?;

    // The last block carrying a timestamp, by the largest block id.
    let last_ts: Option<String> = tx
        .prepare_cached(&format!(
            "{cte}SELECT b.ts FROM blocks b JOIN r ON b.block_id BETWEEN r.lo AND r.hi
              WHERE b.ts IS NOT NULL ORDER BY b.block_id DESC LIMIT 1"
        ))?
        .query_row(rusqlite::params_from_iter(params.iter()), |r| r.get(0))
        .optional()?;

    // The first user message: smallest block id whose content (else text) is non-blank.
    let mut stmt = tx.prepare_cached(&format!(
        "{cte}SELECT b.content, b.text FROM blocks b JOIN r ON b.block_id BETWEEN r.lo AND r.hi
          WHERE b.type = 'user' ORDER BY b.block_id ASC"
    ))?;
    let found = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, Option<String>>(1)?,
        ))
    })?;
    let mut first_user: Option<String> = None;
    for row in found {
        let (content, text) = row?;
        if let Some(body) = content.or(text).filter(|said| !said.trim().is_empty()) {
            first_user = Some(body.chars().take(PREVIEW).collect());
            break;
        }
    }

    let memos: i64 = tx
        .prepare_cached(&format!(
            "{cte}SELECT COUNT(DISTINCT m.name) FROM memos m JOIN r ON m.anchor BETWEEN r.lo AND r.hi"
        ))?
        .query_row(rusqlite::params_from_iter(params.iter()), |r| r.get(0))?;

    put(
        tx,
        session,
        first_user.as_deref(),
        bytes,
        last_ts.as_deref(),
        rounds,
        memos,
    )
}

// Recompute every session's figures; the delete paths call this once instead of tracking deltas.
pub(crate) fn rebuild_all(tx: &Transaction<'_>) -> Result<()> {
    let mut stmt = tx.prepare("SELECT id FROM sessions")?;
    let found = stmt.query_map([], |r| r.get::<_, i64>(0))?;
    let sessions: Vec<i64> = found.collect::<rusqlite::Result<_>>()?;
    for session in sessions {
        rebuild(tx, session)?;
    }
    Ok(())
}

fn put(
    tx: &Transaction<'_>,
    session: i64,
    first_user: Option<&str>,
    bytes: i64,
    last_ts: Option<&str>,
    rounds: i64,
    memos: i64,
) -> Result<()> {
    tx.prepare_cached(
        "INSERT INTO session_stats (session_id, first_user, bytes, last_ts, rounds, memos)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(session_id) DO UPDATE SET
             first_user = excluded.first_user,
             bytes      = excluded.bytes,
             last_ts    = excluded.last_ts,
             rounds     = excluded.rounds,
             memos      = excluded.memos",
    )?
    .execute(rusqlite::params![
        session, first_user, bytes, last_ts, rounds, memos
    ])?;
    Ok(())
}

// Collapse overlapping or adjacent intervals into disjoint, non-touching ones.
fn merge(ranges: Vec<[i64; 2]>) -> Vec<[i64; 2]> {
    let mut sorted = ranges;
    sorted.sort();
    let mut out: Vec<[i64; 2]> = Vec::new();
    for [lo, hi] in sorted {
        match out.last_mut() {
            Some(last) if lo <= last[1] + 1 => last[1] = last[1].max(hi),
            _ => out.push([lo, hi]),
        }
    }
    out
}
