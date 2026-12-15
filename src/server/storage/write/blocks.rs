// Block rows: cached inserts and batched interval updates on turns.

use anyhow::Result;

use super::super::decode::{encode_blocks, parse_blocks};
use super::super::shape::NewBlock;

// Insert one block row using the connection's cached statement and return its new block_id.
pub(crate) fn insert_row(tx: &rusqlite::Transaction<'_>, b: &NewBlock) -> Result<i64> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO blocks (type, content, prefix, suffix,
                usage_total, usage_prompt, usage_completion, usage_cached,
                usage_cache_write, usage_reasoning, call_id, name, args, intent,
                text, first, ok, result, memo, duration_ms, ts, images)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                 ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
    )?;
    stmt.execute(rusqlite::params![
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
pub(crate) fn append_ids(tx: &rusqlite::Transaction<'_>, turn: i64, ids: &[i64]) -> Result<()> {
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
    upd.execute(rusqlite::params![encode_blocks(&index), turn])?;
    Ok(())
}
