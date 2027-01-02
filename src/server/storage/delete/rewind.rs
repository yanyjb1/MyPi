// Rewind: cut a session before one block, either pruning in place or forking a new branch with copied turn intervals.

use anyhow::{Context, Result};
use rusqlite::OptionalExtension;

use super::super::decode::{SESSION_COLS, parse_blocks, session_meta};
use super::super::write::shared::{self, read_turn};
use super::super::write::{stats, tables};
use super::super::writer::Store;
use super::sweep;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub session: i64,
    pub turn: i64,
    pub block: i64,
    pub prune: bool,
}

impl Store {
    // Drop `t.block` and everything after it; returns the session id the caller should stay on.
    pub fn rewind(&mut self, t: Target) -> Result<i64> {
        let turn = read_turn(&self.conn, t.turn)?
            .with_context(|| format!("round {} does not exist", t.turn))?;
        let idx: i64 = self
            .conn
            .query_row(
                "SELECT idx FROM session_turns WHERE session_id = ?1 AND turn_id = ?2",
                rusqlite::params![t.session, t.turn],
                |r| r.get(0),
            )
            .with_context(|| format!("round {} is not in session {}'s list", t.turn, t.session))?;
        anyhow::ensure!(
            turn.blocks
                .iter()
                .any(|[lo, hi]| (*lo..=*hi).contains(&t.block)),
            "block {} is not in round {}",
            t.block,
            t.turn
        );

        if t.prune {
            self.prune_rewind(t, idx, &turn.blocks)
        } else {
            self.fork_rewind(t, idx)
        }
    }

    fn prune_rewind(&mut self, t: Target, idx: i64, blocks: &[[i64; 2]]) -> Result<i64> {
        let kept = before_block(blocks, t.block);
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if kept.is_empty() {
            shared::delete_list_after(&tx, t.session, idx - 1)?;
        } else {
            tables::set_turn_blocks(&tx, t.turn, &kept)?;
            shared::delete_list_after(&tx, t.session, idx)?;
        }
        sweep::run(&tx)?;
        stats::rebuild(&tx, t.session)?;
        tx.commit()?;
        Ok(t.session)
    }

    fn fork_rewind(&mut self, t: Target, target_idx: i64) -> Result<i64> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let source = tx
            .query_row(
                &format!("SELECT {SESSION_COLS} FROM sessions WHERE id = ?1"),
                [t.session],
                session_meta,
            )
            .optional()?
            .with_context(|| format!("session {} does not exist", t.session))?;

        let model = source.provider.zip(source.model);
        let cwd = source.cwd.as_deref().unwrap_or("");
        let started_at = crate::platform::time::now_stamp();
        let new_session = tables::insert_session(
            &tx,
            &started_at,
            cwd,
            model.as_ref(),
            source.name.as_deref(),
            None,
            source.meta,
            Some(t.session),
        )?;

        let prefix: Vec<(
            i64,
            i64,
            i64,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        )> = {
            let mut stmt = tx.prepare(
                "SELECT st.idx, st.turn_id, st.is_compaction, t.blocks, t.stop_reason, t.provider, t.model
                   FROM session_turns st
                   JOIN turns t ON t.turn_id = st.turn_id
                  WHERE st.session_id = ?1 AND st.idx <= ?2
                  ORDER BY st.idx",
            )?;
            let rows = stmt.query_map(rusqlite::params![t.session, target_idx], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };

        let mut turn_map: Vec<(i64, i64)> = Vec::with_capacity(prefix.len());
        for (row_idx, old_turn_id, is_compaction, raw_blocks, stop_reason, provider, model_id) in
            prefix
        {
            let old_blocks = parse_blocks(&raw_blocks)?;
            let ranges = if row_idx == target_idx {
                before_block(&old_blocks, t.block)
            } else {
                old_blocks
            };
            if row_idx == target_idx && ranges.is_empty() {
                continue;
            }
            let turn_model = provider.zip(model_id);
            let new_turn_id =
                tables::insert_turn(&tx, stop_reason.as_deref(), turn_model.as_ref())?;
            tables::set_turn_blocks(&tx, new_turn_id, &ranges)?;
            tx.execute(
                "INSERT INTO session_turns (session_id, idx, turn_id, is_compaction) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![new_session, row_idx, new_turn_id, is_compaction],
            )?;
            turn_map.push((old_turn_id, new_turn_id));
        }

        for (old_turn_id, new_turn_id) in turn_map {
            let cwd_entry: Option<String> = tx
                .query_row(
                    "SELECT cwd FROM cwd_history WHERE session_id = ?1 AND turn_id = ?2",
                    rusqlite::params![t.session, old_turn_id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(dir) = cwd_entry {
                tables::insert_cwd_row(&tx, new_session, new_turn_id, &dir)?;
            }
        }

        stats::rebuild(&tx, new_session)?;
        tx.commit()?;
        Ok(new_session)
    }
}

// Keep only block ids strictly less than `cut`.
fn before_block(blocks: &[[i64; 2]], cut: i64) -> Vec<[i64; 2]> {
    let mut out = Vec::new();
    for [lo, hi] in blocks {
        if *lo >= cut {
            break;
        }
        out.push([*lo, (*hi).min(cut - 1)]);
    }
    out
}
