// The read side: a lent read connection, one accessor per table. A named accessor decodes stored shapes (`0`/`1` as booleans, JSON columns as JSON); a read plan returns the raw column values.

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};

use super::decode::{
    BLOCK_COLS, REQUEST_COLS, SESSION_COLS, TURN_COLS, TURN_FROM, block_from_row, request_from_row,
    session_meta, turn_from_row,
};
use super::pool::ReadPool;
use super::shape::{Block, RequestMeta, SessionMeta, TurnRow};

// A read connection lent by the pool and handed back when it drops.
pub struct Reader {
    conn: Option<Connection>,
    pool: ReadPool,
}

impl Reader {
    pub(super) fn new(conn: Connection, pool: ReadPool) -> Reader {
        Reader {
            conn: Some(conn),
            pool,
        }
    }

    // The reader's one connection: it is only taken out when the reader drops.
    fn conn(&self) -> &Connection {
        self.conn.as_ref().expect("a reader holds its connection")
    }

    // Every session row.
    pub fn sessions(&self) -> Result<Vec<Value>> {
        self.rows(
            &format!("SELECT {SESSION_COLS} FROM sessions ORDER BY id"),
            rusqlite::params![],
            |r| Ok(session_json(session_meta(r)?)),
        )
    }

    // One session row.
    pub fn session(&self, id: i64) -> Result<Option<Value>> {
        self.one(
            &format!("SELECT {SESSION_COLS} FROM sessions WHERE id = ?1"),
            [id],
            |r| Ok(session_json(session_meta(r)?)),
        )
    }

    // The session's round list, in order: which turn sits where.
    pub fn list(&self, session: i64) -> Result<Vec<Value>> {
        self.rows(
            "SELECT idx, turn_id, is_compaction FROM session_turns
              WHERE session_id = ?1 ORDER BY idx",
            [session],
            |r| {
                Ok(json!({
                    "idx": r.get::<_, i64>(0)?,
                    "turn_id": r.get::<_, i64>(1)?,
                    "is_compaction": r.get::<_, i64>(2)? != 0,
                }))
            },
        )
    }

    // Every turn the session's list holds, in list order.
    pub fn turns(&self, session: i64) -> Result<Vec<Value>> {
        self.rows(
            &format!(
                "SELECT {TURN_COLS} {TURN_FROM}
                  JOIN session_turns st ON st.turn_id = t.turn_id
                  WHERE st.session_id = ?1 ORDER BY st.idx"
            ),
            [session],
            |r| Ok(turn_json(turn_from_row(r)?)),
        )
    }

    // One turn row.
    pub fn turn(&self, turn_id: i64) -> Result<Option<Value>> {
        self.one(
            &format!("SELECT {TURN_COLS} {TURN_FROM} WHERE t.turn_id = ?1"),
            [turn_id],
            |r| Ok(turn_json(turn_from_row(r)?)),
        )
    }

    // Every block id the session's list references, as closed intervals in list order.
    pub fn ranges(&self, session: i64) -> Result<Vec<[i64; 2]>> {
        let mut stmt = self.conn().prepare_cached(&format!(
            "SELECT {TURN_COLS} {TURN_FROM}
              JOIN session_turns st ON st.turn_id = t.turn_id
              WHERE st.session_id = ?1 ORDER BY st.idx"
        ))?;
        let found = stmt.query_map([session], turn_from_row)?;
        let mut out = Vec::new();
        for row in found {
            out.extend(row?.blocks);
        }
        Ok(out)
    }

    // One session's list figures as SQL aggregates: first user text, byte volume, last ts, round and memo counts.
    pub fn session_stats(
        &self,
        session: i64,
        ranges: &[[i64; 2]],
    ) -> Result<(Option<String>, i64, Option<String>, i64, i64)> {
        let mut stmt = self
            .conn()
            .prepare_cached("SELECT COUNT(*) FROM session_turns WHERE session_id = ?1")?;
        let rounds: i64 = stmt.query_row([session], |r| r.get(0))?;
        if ranges.is_empty() {
            return Ok((None, 0, None, rounds, 0));
        }
        // Each interval binds two ids; the balanced OR keeps deep sessions under SQLite's expression cap.
        let block_terms: Vec<String> = ranges
            .iter()
            .map(|_| "block_id BETWEEN ? AND ?".to_string())
            .collect();
        let any_block = any_of(&block_terms);
        let memo_terms: Vec<String> = ranges
            .iter()
            .map(|_| "anchor BETWEEN ? AND ?".to_string())
            .collect();
        let any_memo = any_of(&memo_terms);
        let mut params: Vec<rusqlite::types::Value> = Vec::with_capacity(ranges.len() * 2);
        for [lo, hi] in ranges {
            params.push(rusqlite::types::Value::Integer(*lo));
            params.push(rusqlite::types::Value::Integer(*hi));
        }
        let bytes: i64 = self.conn().query_row(
            &format!(
                "SELECT COALESCE(SUM(COALESCE(LENGTH(CAST(content AS BLOB)),0)+COALESCE(LENGTH(CAST(text AS BLOB)),0)+COALESCE(LENGTH(CAST(result AS BLOB)),0)),0) FROM blocks WHERE {any_block}"
            ),
            rusqlite::params_from_iter(params.iter()),
            |r| r.get(0),
        )?;
        let mut stmt = self.conn().prepare(&format!(
            "SELECT ts FROM blocks WHERE ({any_block}) AND ts IS NOT NULL ORDER BY block_id DESC LIMIT 1"
        ))?;
        let last_ts: Option<String> = stmt
            .query_row(rusqlite::params_from_iter(params.iter()), |r| r.get(0))
            .optional()?;
        let mut stmt = self.conn().prepare(&format!(
            "SELECT content, text FROM blocks WHERE ({any_block}) AND type = 'user' ORDER BY block_id ASC"
        ))?;
        let found = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
            ))
        })?;
        let mut first_user = None;
        for row in found {
            let (content, text) = row?;
            let body = content.or(text).filter(|said| !said.trim().is_empty());
            if let Some(body) = body {
                first_user = Some(body);
                break;
            }
        }
        let memos: i64 = self.conn().query_row(
            &format!("SELECT COUNT(DISTINCT name) FROM memos WHERE {any_memo}"),
            rusqlite::params_from_iter(params.iter()),
            |r| r.get(0),
        )?;
        Ok((first_user, bytes, last_ts, rounds, memos))
    }

    // One round's block intervals, in order.
    pub fn turn_ranges(&self, turn_id: i64) -> Result<Vec<[i64; 2]>> {
        let mut stmt = self.conn().prepare_cached(&format!(
            "SELECT {TURN_COLS} {TURN_FROM} WHERE t.turn_id = ?1"
        ))?;
        let mut found = stmt.query_map([turn_id], turn_from_row)?;
        match found.next() {
            Some(row) => Ok(row?.blocks),
            None => Ok(Vec::new()),
        }
    }

    // One request archive row.
    pub fn request(&self, request_id: i64) -> Result<Option<Value>> {
        let found = self
            .conn()
            .query_row(
                &format!("SELECT {REQUEST_COLS} FROM request_meta WHERE request_id = ?1"),
                [request_id],
                request_from_row,
            )
            .optional()?;
        found
            .map(|(id, _, meta)| request_json(id, meta))
            .transpose()
    }

    // The blocks these closed id ranges cover, in id order.
    pub fn blocks(&self, ranges: &[[i64; 2]]) -> Result<Vec<Value>> {
        let mut stmt = self.conn().prepare_cached(&format!(
            "SELECT {BLOCK_COLS} FROM blocks
              WHERE block_id BETWEEN ?1 AND ?2 ORDER BY block_id"
        ))?;
        let mut out = Vec::new();
        for [lo, hi] in ranges {
            if lo > hi {
                bail!("reversed range: [{lo}, {hi}]");
            }
            let found = stmt.query_map([lo, hi], |r| Ok(block_json(block_from_row(r)?)))?;
            out.extend(found.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        Ok(out)
    }

    // One block.
    pub fn block(&self, id: i64) -> Result<Option<Value>> {
        self.one(
            &format!("SELECT {BLOCK_COLS} FROM blocks WHERE block_id = ?1"),
            [id],
            |r| Ok(block_json(block_from_row(r)?)),
        )
    }

    // The artifact an oversized tool output spilled into.
    pub fn artifact(&self, block_id: i64) -> Result<Option<Value>> {
        self.one(
            "SELECT name, total_lines, content, hash, reference
               FROM artifacts WHERE block_id = ?1",
            [block_id],
            |r| {
                Ok(json!({
                    "block_id": block_id,
                    "name": r.get::<_, String>(0)?,
                    "total_lines": r.get::<_, i64>(1)?,
                    "content": r.get::<_, String>(2)?,
                    "hash": r.get::<_, String>(3)?,
                    "reference": r.get::<_, String>(4)?,
                }))
            },
        )
    }

    // Every artifact row a reference spelling matches. Equal text may have several block rows; they carry the same reference and content.
    pub fn artifacts_by_ref(&self, reference: &str) -> Result<Vec<Value>> {
        self.rows(
            "SELECT block_id, name, total_lines, content, hash, reference
               FROM artifacts WHERE reference = ?1 ORDER BY block_id",
            [reference],
            |r| {
                Ok(json!({
                    "block_id": r.get::<_, i64>(0)?,
                    "name": r.get::<_, String>(1)?,
                    "total_lines": r.get::<_, i64>(2)?,
                    "content": r.get::<_, String>(3)?,
                    "hash": r.get::<_, String>(4)?,
                    "reference": r.get::<_, String>(5)?,
                }))
            },
        )
    }

    // Every memo version, oldest first; `anchor` is null for the global scope.
    pub fn memos(&self) -> Result<Vec<Value>> {
        self.rows(
            "SELECT id, anchor, name, content, ts FROM memos ORDER BY id",
            rusqlite::params![],
            |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "anchor": r.get::<_, Option<i64>>(1)?,
                    "name": r.get::<_, String>(2)?,
                    "content": r.get::<_, String>(3)?,
                    "ts": r.get::<_, String>(4)?,
                }))
            },
        )
    }

    // Every alias, oldest first.
    pub fn aliases(&self) -> Result<Vec<Value>> {
        self.rows(
            "SELECT id, anchor, name, command, ts FROM aliases ORDER BY id",
            rusqlite::params![],
            |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "anchor": r.get::<_, i64>(1)?,
                    "name": r.get::<_, String>(2)?,
                    "command": r.get::<_, String>(3)?,
                    "ts": r.get::<_, String>(4)?,
                }))
            },
        )
    }

    // Run one read plan. Columns are validated against the sheet; values are bound.
    pub fn query(&self, plan: &super::query::Query) -> Result<Vec<Value>> {
        use super::query::{Cond, Order};
        use rusqlite::types::Value as Sql;

        let columns: Vec<(&'static str, &'static str)> = if plan.columns.is_empty() {
            plan.sheet.columns().to_vec()
        } else {
            let mut out = Vec::with_capacity(plan.columns.len());
            for name in &plan.columns {
                match plan.sheet.column(name) {
                    Some(sql) => out.push((*name, sql)),
                    None => bail!("no column `{name}` in {}", plan.sheet.name()),
                }
            }
            out
        };
        let select = columns
            .iter()
            .map(|(logical, sql)| format!("{sql} AS \"{logical}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let mut sql = format!("SELECT {select} FROM {}", plan.sheet.name());
        let mut params: Vec<Sql> = Vec::new();
        let mut parts: Vec<String> = Vec::new();
        for cond in &plan.filter {
            match cond {
                Cond::Eq(column, value) => {
                    let column = column_of(plan, column)?;
                    parts.push(format!("{column} = ?"));
                    params.push(bind(value));
                }
                Cond::In(column, values) => {
                    let column = column_of(plan, column)?;
                    if values.is_empty() {
                        parts.push("0".to_string());
                        continue;
                    }
                    let marks = vec!["?"; values.len()].join(", ");
                    parts.push(format!("{column} IN ({marks})"));
                    params.extend(values.iter().map(bind));
                }
                Cond::Contains(column, text) => {
                    let column = column_of(plan, column)?;
                    parts.push(format!("{column} LIKE '%' || ? || '%'"));
                    params.push(Sql::Text(text.clone()));
                }
                Cond::Within(column, ranges) => {
                    let column = column_of(plan, column)?;
                    if ranges.is_empty() {
                        parts.push("0".to_string());
                        continue;
                    }
                    let each: Vec<String> = ranges
                        .iter()
                        .map(|_| format!("{column} BETWEEN ? AND ?"))
                        .collect();
                    parts.push(any_of(&each));
                    for [lo, hi] in ranges {
                        params.push(Sql::Integer(*lo));
                        params.push(Sql::Integer(*hi));
                    }
                }
                Cond::Null(column) => {
                    parts.push(format!("{} IS NULL", column_of(plan, column)?));
                }
            }
        }
        if !parts.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&parts.join(" AND "));
        }
        if let Some((column, order)) = plan.order {
            let direction = match order {
                Order::Asc => "ASC",
                Order::Desc => "DESC",
            };
            sql.push_str(&format!(
                " ORDER BY {} {direction}",
                column_of(plan, column)?
            ));
        }
        if let Some(limit) = plan.limit {
            sql.push_str(" LIMIT ?");
            params.push(Sql::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));
        }

        let mut stmt = self.conn().prepare(&sql)?;
        let found = stmt.query_map(rusqlite::params_from_iter(params.iter()), |row| {
            let mut object = serde_json::Map::new();
            for (index, (logical, _)) in columns.iter().enumerate() {
                object.insert((*logical).to_string(), cell(row.get_ref(index)?));
            }
            Ok(Value::Object(object))
        })?;
        Ok(found.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn rows(
        &self,
        sql: &str,
        params: impl rusqlite::Params,
        row: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<Value>,
    ) -> Result<Vec<Value>> {
        let mut stmt = self.conn().prepare_cached(sql)?;
        let found = stmt.query_map(params, row)?;
        Ok(found.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn one(
        &self,
        sql: &str,
        params: impl rusqlite::Params,
        row: impl FnOnce(&rusqlite::Row<'_>) -> rusqlite::Result<Value>,
    ) -> Result<Option<Value>> {
        let mut stmt = self.conn().prepare_cached(sql)?;
        Ok(stmt.query_row(params, row).optional()?)
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // The slot empties here and nowhere else, so the connection the pool lent goes back whole.
        if let Some(conn) = self.conn.take() {
            self.pool.take_back(conn);
        }
    }
}

fn column_of(plan: &super::query::Query, name: &str) -> Result<&'static str> {
    match plan.sheet.column(name) {
        Some(column) => Ok(column),
        None => bail!("no column `{name}` in {}", plan.sheet.name()),
    }
}

// `terms` ORed as a balanced tree: a flat chain nests past SQLite's 1000-node expression cap once a session has a thousand block ranges, and halving keeps the depth at `log2(len)`.
fn any_of(terms: &[String]) -> String {
    match terms {
        [] => "0".to_string(),
        [only] => only.clone(),
        many => {
            let mid = many.len() / 2;
            format!("({} OR {})", any_of(&many[..mid]), any_of(&many[mid..]))
        }
    }
}

fn bind(value: &super::query::Val) -> rusqlite::types::Value {
    use super::query::Val;
    use rusqlite::types::Value as Sql;
    match value {
        Val::Int(number) => Sql::Integer(*number),
        Val::Text(text) => Sql::Text(text.clone()),
    }
}

fn cell(value: rusqlite::types::ValueRef<'_>) -> Value {
    use rusqlite::types::ValueRef;
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(number) => Value::from(number),
        ValueRef::Real(number) => Value::from(number),
        ValueRef::Text(text) => Value::String(String::from_utf8_lossy(text).into_owned()),
        ValueRef::Blob(_) => Value::Null,
    }
}

fn session_json(row: SessionMeta) -> Value {
    json!({
        "id": row.id,
        "name": row.name,
        "started_at": row.started_at,
        "cwd": row.cwd,
        "provider": row.provider,
        "model": row.model,
        "anchor": row.anchor,
        "meta": row.meta,
    })
}

fn turn_json(row: TurnRow) -> Value {
    json!({
        "turn_id": row.turn_id,
        "ranges": row.blocks,
        "stop_reason": row.stop_reason,
        "provider": row.provider,
        "model": row.model,
    })
}

fn request_json(request_id: i64, row: RequestMeta) -> Result<Value> {
    Ok(json!({
        "request_id": request_id,
        "model": row.model,
        "provider": row.provider,
        "system": row.system,
        "tools": json_column(&row.tools_json, "request tools")?,
        "baseline_prompt": row.baseline_prompt,
    }))
}

fn block_json(row: Block) -> Value {
    json!({
        "id": row.id,
        "kind": row.kind.as_str(),
        "content": row.content,
        "prefix": row.prefix,
        "suffix": row.suffix,
        "usage_total": row.usage_total,
        "usage_prompt": row.usage_prompt,
        "usage_completion": row.usage_completion,
        "usage_cached": row.usage_cached,
        "usage_cache_write": row.usage_cache_write,
        "usage_reasoning": row.usage_reasoning,
        "call_id": row.call_id,
        "name": row.name,
        "args": row.args,
        "intent": row.intent,
        "text": row.text,
        "first": row.first,
        "ok": row.ok,
        "result": row.result,
        "memo": row.memo,
        "duration_ms": row.duration_ms,
        "ts": row.ts,
    })
}

// A column that holds JSON: an unreadable value is a broken row, never silently empty.
fn json_column(raw: &str, what: &str) -> Result<Value> {
    serde_json::from_str(raw).with_context(|| format!("a {what} column is unreadable"))
}
