// Direct per-table SQL write primitives for sessions, turns, blocks, artifacts, memos, and aliases.

use anyhow::Result;
use rusqlite::{Transaction, params};

use super::super::decode::{encode_blocks, parse_blocks};
use super::super::shape::NewBlock;

// A new session row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_session(
    tx: &Transaction<'_>,
    started_at: &str,
    cwd: &str,
    model: Option<&(String, String)>,
    name: Option<&str>,
    anchor: Option<i64>,
    meta: Option<i64>,
    parent: Option<i64>,
) -> Result<i64> {
    let (provider, id) = match model {
        Some((p, m)) => (Some(p.as_str()), Some(m.as_str())),
        None => (None, None),
    };
    tx.execute(
        "INSERT INTO sessions (started_at, cwd, provider, model, name, anchor, meta, parent)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![started_at, cwd, provider, id, name, anchor, meta, parent],
    )?;
    Ok(tx.last_insert_rowid())
}

// `sessions.name` (`None` = clear it).
pub(crate) fn rename_session(tx: &Transaction<'_>, session: i64, name: Option<&str>) -> Result<()> {
    tx.execute(
        "UPDATE sessions SET name = ?1 WHERE id = ?2",
        params![name, session],
    )?;
    Ok(())
}

// `sessions.provider` + `sessions.model` (`None` = follow the configured default).
pub(crate) fn switch_session(
    tx: &Transaction<'_>,
    session: i64,
    model: Option<&(String, String)>,
) -> Result<()> {
    let (p, m) = match model {
        Some((p, m)) => (Some(p.as_str()), Some(m.as_str())),
        None => (None, None),
    };
    tx.execute(
        "UPDATE sessions SET provider = ?1, model = ?2 WHERE id = ?3",
        params![p, m, session],
    )?;
    Ok(())
}

// `sessions.cwd`.
pub(crate) fn move_cwd(tx: &Transaction<'_>, session: i64, cwd: &str) -> Result<()> {
    tx.execute(
        "UPDATE sessions SET cwd = ?1 WHERE id = ?2",
        params![cwd, session],
    )?;
    Ok(())
}

// One `cwd_history` row: this round's working directory.
pub(crate) fn insert_cwd_row(
    tx: &Transaction<'_>,
    session: i64,
    turn: i64,
    cwd: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO cwd_history (session_id, turn_id, cwd) VALUES (?1, ?2, ?3)
         ON CONFLICT(session_id, turn_id) DO UPDATE SET cwd = ?3",
        params![session, turn, cwd],
    )?;
    Ok(())
}

// A new round row.
pub(crate) fn insert_turn(
    tx: &Transaction<'_>,
    stop_reason: Option<&str>,
    model: Option<&(String, String)>,
) -> Result<i64> {
    let (provider, id) = match model {
        Some((provider, id)) => (Some(provider.as_str()), Some(id.as_str())),
        None => (None, None),
    };
    let mut stmt =
        tx.prepare_cached("INSERT INTO turns (stop_reason, provider, model) VALUES (?1, ?2, ?3)")?;
    stmt.execute(params![stop_reason, provider, id])?;
    Ok(tx.last_insert_rowid())
}

// `turns.stop_reason`.
pub(crate) fn settle_turn(
    tx: &Transaction<'_>,
    turn: i64,
    stop_reason: Option<&str>,
) -> Result<()> {
    let mut stmt = tx.prepare_cached("UPDATE turns SET stop_reason = ?1 WHERE turn_id = ?2")?;
    stmt.execute(params![stop_reason, turn])?;
    Ok(())
}

// `turns.blocks`: the intervals this round occupies.
pub(crate) fn turn_ranges(tx: &Transaction<'_>, turn: i64) -> Result<Vec<[i64; 2]>> {
    let mut stmt = tx.prepare_cached("SELECT blocks FROM turns WHERE turn_id = ?1")?;
    let raw: String = stmt.query_row([turn], |r| r.get(0))?;
    parse_blocks(&raw)
}

// Overwrite `turns.blocks` with explicit intervals.
pub(crate) fn set_turn_blocks(tx: &Transaction<'_>, turn: i64, ranges: &[[i64; 2]]) -> Result<()> {
    let mut stmt = tx.prepare_cached("UPDATE turns SET blocks = ?1 WHERE turn_id = ?2")?;
    stmt.execute(params![encode_blocks(ranges), turn])?;
    Ok(())
}

// Insert one block row using the connection's cached statement and return its new block_id.
pub(crate) fn insert_block(tx: &Transaction<'_>, b: &NewBlock) -> Result<i64> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO blocks (type, content, prefix, suffix,
                usage_total, usage_prompt, usage_completion, usage_cached,
                usage_cache_write, usage_reasoning, call_id, name, args, intent,
                text, first, ok, result, memo, duration_ms, ts, images)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                 ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
    )?;
    stmt.execute(params![
        b.kind.as_str(),
        b.content,
        b.prefix,
        b.suffix,
        b.usage_total.map(|v| v as i64),
        b.usage_prompt.map(|v| v as i64),
        b.usage_completion.map(|v| v as i64),
        b.usage_cached.map(|v| v as i64),
        b.usage_cache_write.map(|v| v as i64),
        b.usage_reasoning.map(|v| v as i64),
        b.call_id,
        b.name,
        b.args,
        b.intent,
        b.text,
        b.first.map(|v| v as i64),
        b.ok.as_ref().map(|v| v.to_string()),
        b.result,
        b.memo,
        b.duration_ms,
        b.ts,
        b.images,
    ])?;
    Ok(tx.last_insert_rowid())
}

// Merge a batch of newly inserted block ids into `turns.blocks` with one SELECT and one UPDATE.
pub(crate) fn append_block_ids(tx: &Transaction<'_>, turn: i64, ids: &[i64]) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut sel = tx.prepare_cached("SELECT blocks FROM turns WHERE turn_id = ?1")?;
    let raw: String = sel.query_row([turn], |r| r.get(0))?;
    let mut index = parse_blocks(&raw)?;
    for &id in ids {
        match index.last_mut() {
            Some(last) if last[1] + 1 == id => last[1] = id,
            _ => index.push([id, id]),
        }
    }
    let mut upd = tx.prepare_cached("UPDATE turns SET blocks = ?1 WHERE turn_id = ?2")?;
    upd.execute(params![encode_blocks(&index), turn])?;
    Ok(())
}

// One artifact row: full text of an oversized tool result keyed by its block.
pub(crate) fn insert_artifact(
    tx: &Transaction<'_>,
    block: i64,
    name: &str,
    content: &str,
    hash: &str,
    reference: &str,
) -> Result<()> {
    let total_lines = content.lines().count() as i64;
    tx.execute(
        "INSERT INTO artifacts (block_id, name, total_lines, content, hash, reference)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![block, name, total_lines, content, hash, reference],
    )?;
    Ok(())
}

// One memo row; `anchor` `None` is the global scope.
pub(crate) fn insert_memo(
    tx: &Transaction<'_>,
    anchor: Option<i64>,
    name: &str,
    content: &str,
    ts: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO memos (anchor, name, content, ts) VALUES (?1, ?2, ?3, ?4)",
        params![anchor, name, content, ts],
    )?;
    Ok(())
}

// One alias row anchored on the block that wrote it.
pub(crate) fn insert_alias(
    tx: &Transaction<'_>,
    anchor: i64,
    name: &str,
    command: &str,
    ts: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO aliases (anchor, name, command, ts) VALUES (?1, ?2, ?3, ?4)",
        params![anchor, name, command, ts],
    )?;
    Ok(())
}
