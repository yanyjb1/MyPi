// One submission is one transaction: the rows run in order, either all or none.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::super::shape::{BlockKind, Landed, Ref, Row, Structure, Submit};
use super::{shared, stats, tables};

// How a committed submission affects cached usage aggregation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UsageChange {
    None,
    Append,
    Structural,
}

// Carry one submission out. Ids the rows cannot know come back here, with the structure pieces the closed turns produced.
pub(crate) fn apply(conn: &mut Connection, submit: Submit) -> Result<(Landed, UsageChange)> {
    let change = classify_usage(&submit.rows);
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut ids = vec![0i64; submit.rows.len()];
    let mut pieces: Vec<Structure> = Vec::new();
    let mut pending_blocks: HashMap<i64, Vec<i64>> = HashMap::new();
    for (at, row) in submit.rows.iter().enumerate() {
        ids[at] = one(&tx, row, &ids, &mut pieces, &mut pending_blocks)?;
    }
    for (turn, block_ids) in pending_blocks {
        tables::append_block_ids(&tx, turn, &block_ids)?;
    }
    rebuild_dirty(&tx, &submit.rows, &ids)?;
    tx.commit()?;
    Ok((Landed { ids, pieces }, change))
}

fn classify_usage(rows: &[Row]) -> UsageChange {
    let mut change = UsageChange::None;
    for row in rows {
        match row {
            Row::Session {
                anchor: Some(_), ..
            }
            | Row::Session {
                parent: Some(_), ..
            }
            | Row::Compact { .. }
            | Row::Borrow { .. }
            | Row::Baseline { .. } => return UsageChange::Structural,
            Row::List { .. } => change = UsageChange::Append,
            Row::Block { block, .. } if block.usage_prompt.is_some() => {
                change = UsageChange::Append;
            }
            _ => {}
        }
    }
    change
}

// Update session_stats in O(1) for normal appends; fall back to full rebuild only on memo/borrow mutations.
fn rebuild_dirty(tx: &rusqlite::Transaction<'_>, rows: &[Row], ids: &[i64]) -> Result<()> {
    #[derive(Default)]
    struct Delta {
        first_user: Option<String>,
        bytes: i64,
        last_ts: Option<String>,
        rounds: i64,
    }

    let mut deltas: HashMap<i64, Delta> = HashMap::new();
    let mut turn_sessions: HashMap<i64, Option<i64>> = HashMap::new();
    let mut full_rebuild: HashSet<i64> = HashSet::new();

    for (at, row) in rows.iter().enumerate() {
        match row {
            Row::Session { .. } => {
                let session = ids[at];
                if session > 0 {
                    deltas.entry(session).or_default();
                }
            }
            Row::List { session, .. } => {
                if *session > 0 {
                    deltas.entry(*session).or_default().rounds += 1;
                }
            }
            Row::Block { turn, block } => {
                let turn_id = id_of(ids, turn)?;
                let session = match turn_sessions.get(&turn_id) {
                    Some(found) => *found,
                    None => {
                        let found = shared::session_of_turn(tx, turn_id)?;
                        turn_sessions.insert(turn_id, found);
                        found
                    }
                };
                let Some(session) = session.filter(|s| *s > 0) else {
                    continue;
                };
                let entry = deltas.entry(session).or_default();
                entry.bytes += block.content.as_deref().map_or(0, str::len) as i64
                    + block.text.as_deref().map_or(0, str::len) as i64
                    + block.result.as_deref().map_or(0, str::len) as i64;
                if let Some(ts) = block.ts.as_deref() {
                    entry.last_ts = Some(ts.to_string());
                }
                if block.kind == BlockKind::User
                    && entry.first_user.is_none()
                    && let Some(body) = block
                        .content
                        .as_deref()
                        .or(block.text.as_deref())
                        .filter(|said| !said.trim().is_empty())
                {
                    entry.first_user = Some(body.chars().take(stats::PREVIEW).collect());
                }
            }
            Row::Memo {
                anchor: Some(anchor),
                ..
            } => {
                if let Some(session) = shared::session_of_block(tx, id_of(ids, anchor)?)?
                    && session > 0
                {
                    full_rebuild.insert(session);
                }
            }
            Row::Borrow { turn, .. } => {
                let turn_id = id_of(ids, turn)?;
                if let Some(session) = shared::session_of_turn(tx, turn_id)?
                    && session > 0
                {
                    full_rebuild.insert(session);
                }
            }
            _ => {}
        }
    }

    for (session, delta) in deltas {
        if full_rebuild.contains(&session) {
            continue;
        }
        stats::apply_delta(
            tx,
            session,
            delta.first_user.as_deref(),
            delta.bytes,
            delta.last_ts.as_deref(),
            delta.rounds,
        )?;
    }
    for session in full_rebuild {
        stats::rebuild(tx, session)?;
    }
    Ok(())
}

// Carry one row out, returning the id it produced (`0` when it produced none).
fn one(
    tx: &rusqlite::Transaction<'_>,
    row: &Row,
    ids: &[i64],
    pieces: &mut Vec<Structure>,
    pending_blocks: &mut HashMap<i64, Vec<i64>>,
) -> Result<i64> {
    Ok(match row {
        Row::Session {
            started_at,
            cwd,
            model,
            name,
            anchor,
            meta,
            parent,
        } => {
            let anchor = match anchor {
                Some(a) => Some(id_of(ids, a)?),
                None => None,
            };
            let meta = match meta {
                Some(m) => Some(id_of(ids, m)?),
                None => None,
            };
            let parent = match parent {
                Some(p) => Some(id_of(ids, p)?),
                None => None,
            };
            tables::insert_session(
                tx,
                started_at,
                cwd,
                model.as_ref(),
                name.as_deref(),
                anchor,
                meta,
                parent,
            )?
        }
        Row::Rename { session, name } => {
            tables::rename_session(tx, *session, name.as_deref())?;
            0
        }
        Row::Switch { session, model } => {
            tables::switch_session(tx, *session, model.as_ref())?;
            0
        }
        Row::MoveCwd { session, cwd } => {
            tables::move_cwd(tx, *session, cwd)?;
            0
        }
        Row::Turn { stop_reason, model } => {
            tables::insert_turn(tx, stop_reason.as_deref(), model.as_ref())?
        }
        Row::Settle { turn, stop_reason } => {
            let turn = id_of(ids, turn)?;
            if let Some(block_ids) = pending_blocks.remove(&turn) {
                tables::append_block_ids(tx, turn, &block_ids)?;
            }
            tables::settle_turn(tx, turn, stop_reason.as_deref())?;
            if let Some(session) = shared::session_of_turn(tx, turn)? {
                pieces.push(Structure {
                    session,
                    turn,
                    ranges: tables::turn_ranges(tx, turn)?,
                    compact: shared::is_compaction(tx, session, turn)?,
                });
            }
            0
        }
        Row::Request { meta } => shared::put_request_meta(tx, meta)?,
        Row::Baseline { request, prompt } => {
            shared::lower_baseline(tx, id_of(ids, request)?, *prompt)?;
            0
        }
        Row::Block { turn, block } => {
            let turn = id_of(ids, turn)?;
            let id = tables::insert_block(tx, block)?;
            pending_blocks.entry(turn).or_default().push(id);
            id
        }
        Row::Artifact {
            block,
            name,
            content,
            hash,
            reference,
        } => {
            tables::insert_artifact(tx, id_of(ids, block)?, name, content, hash, reference)?;
            0
        }
        Row::Memo {
            anchor,
            name,
            content,
            ts,
        } => {
            let anchor = match anchor {
                Some(anchor) => Some(id_of(ids, anchor)?),
                None => None,
            };
            tables::insert_memo(tx, anchor, name, content, ts)?;
            0
        }
        Row::Alias {
            anchor,
            name,
            command,
            ts,
        } => {
            tables::insert_alias(tx, id_of(ids, anchor)?, name, command, ts)?;
            0
        }
        Row::Cwd { session, turn, cwd } => {
            tables::insert_cwd_row(tx, *session, id_of(ids, turn)?, cwd)?;
            0
        }
        Row::List { session, turn } => {
            shared::append_list_row(tx, *session, id_of(ids, turn)?)?;
            0
        }
        Row::Compact { session, turn } => {
            shared::mark_compaction(tx, *session, id_of(ids, turn)?)?;
            0
        }
        Row::Borrow { turn, ranges } => {
            let turn = id_of(ids, turn)?;
            pending_blocks.remove(&turn);
            tables::set_turn_blocks(tx, turn, ranges)?;
            0
        }
    })
}

// The id a reference names: a number the caller knew, or an earlier row's own id.
fn id_of(ids: &[i64], r: &Ref) -> Result<i64> {
    match r {
        Ref::Known(id) => Ok(*id),
        Ref::Batch(at) => ids
            .get(*at)
            .copied()
            .filter(|id| *id > 0)
            .with_context(|| format!("row {at} produced no id")),
    }
}
