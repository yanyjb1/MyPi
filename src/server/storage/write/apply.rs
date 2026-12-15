//! One submission is one transaction: the rows run in order, either all or none.

use std::collections::HashSet;

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::super::shape::{Landed, Ref, Row, Structure, Submit};
use super::{aliases, artifacts, blocks, memos, sessions, shared, stats, turns};

/// Carry one submission out. Ids the rows cannot know come back here, with the structure pieces
/// the closed turns produced.
pub(crate) fn apply(conn: &mut Connection, submit: Submit) -> Result<Landed> {
    let tx = conn.transaction()?;
    let mut ids = vec![0i64; submit.rows.len()];
    let mut pieces: Vec<Structure> = Vec::new();
    for (at, row) in submit.rows.iter().enumerate() {
        ids[at] = one(&tx, row, &ids, &mut pieces)?;
    }
    rebuild_dirty(&tx, &submit.rows, &ids)?;
    tx.commit()?;
    Ok(Landed { ids, pieces })
}

/// Rebuild the stats cache for every session this submission left stale. A block reaches its
/// session only through the list rows that link turns to it, so this runs after every row landed.
fn rebuild_dirty(tx: &rusqlite::Transaction<'_>, rows: &[Row], ids: &[i64]) -> Result<()> {
    let mut turns: HashSet<i64> = HashSet::new();
    let mut sessions: HashSet<i64> = HashSet::new();
    for (at, row) in rows.iter().enumerate() {
        match row {
            Row::Block { turn, .. } => {
                turns.insert(id_of(ids, turn)?);
            }
            Row::List { session, .. } => {
                sessions.insert(*session);
            }
            Row::Session { .. } => {
                sessions.insert(ids[at]);
            }
            Row::Memo {
                anchor: Some(anchor),
                ..
            } => {
                if let Some(session) = shared::session_of_block(tx, id_of(ids, anchor)?)? {
                    sessions.insert(session);
                }
            }
            _ => {}
        }
    }
    for turn in turns {
        if let Some(session) = shared::session_of_turn(tx, turn)? {
            sessions.insert(session);
        }
    }
    for session in sessions {
        if session > 0 {
            stats::rebuild(tx, session)?;
        }
    }
    Ok(())
}

/// Carry one row out, returning the id it produced (`0` when it produced none).
fn one(
    tx: &rusqlite::Transaction<'_>,
    row: &Row,
    ids: &[i64],
    pieces: &mut Vec<Structure>,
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
            sessions::insert(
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
            sessions::rename(tx, *session, name.as_deref())?;
            0
        }
        Row::Switch { session, model } => {
            sessions::switch(tx, *session, model.as_ref())?;
            0
        }
        Row::MoveCwd { session, cwd } => {
            sessions::move_cwd(tx, *session, cwd)?;
            0
        }
        Row::Turn { stop_reason, model } => {
            turns::insert(tx, stop_reason.as_deref(), model.as_ref())?
        }
        Row::Settle { turn, stop_reason } => {
            let turn = id_of(ids, turn)?;
            turns::settle(tx, turn, stop_reason.as_deref())?;
            if let Some(session) = shared::session_of_turn(tx, turn)? {
                pieces.push(Structure {
                    session,
                    turn,
                    ranges: turns::ranges(tx, turn)?,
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
            blocks::insert(tx, turn, block)?.id
        }
        Row::Artifact {
            block,
            name,
            content,
            hash,
            reference,
        } => {
            artifacts::insert(tx, id_of(ids, block)?, name, content, hash, reference)?;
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
            memos::insert(tx, anchor, name, content, ts)?;
            0
        }
        Row::Alias {
            anchor,
            name,
            command,
            ts,
        } => {
            aliases::insert(tx, id_of(ids, anchor)?, name, command, ts)?;
            0
        }
        Row::Cwd { session, turn, cwd } => {
            sessions::cwd_row(tx, *session, id_of(ids, turn)?, cwd)?;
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
            turns::set_blocks(tx, id_of(ids, turn)?, ranges)?;
            0
        }
    })
}

/// The id a reference names: a number the caller knew, or an earlier row's own id.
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
