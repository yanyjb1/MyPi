# storage architecture

What the pieces are and how they relate. The design and its reasoning are in `README.md`; this file
describes the code as it stands.

---

## Files

1. `mod.rs` — declarations and exports.
2. `path.rs` — the database's file name and its default location.
3. `schema.rs` — `prepare(path)`, the tables, the block indexes, `SCHEMA_VERSION`; a mismatch rebuilds.
4. `shape.rs` — every value crossing the boundary: blocks, rows, session anchors, submissions, references, the round structure.
5. `decode.rs` — column lists (`SESSION_COLS`, `TURN_COLS`, `REQUEST_COLS`, `BLOCK_COLS`) and row decoders, private to the reader.
6. `query.rs` — `Sheet`, `Cond`, `Val`, `Order`, `Query`: a read plan; logical column names, no SQL.
7. `pool.rs` — `ReadPool`: the bounded set of read-only connections, borrowed and returned.
8. `reader.rs` — `Reader`: one borrowed connection, one accessor per table, rows out as JSON; `query(plan)`.
9. `writer/mod.rs` — declarations and exports.
10. `writer/handle.rs` — the `Writer` handle and what the thread owns.
11. `writer/job.rs` — one queue job and its answer.
12. `writer/thread.rs` — the thread body.
13. `write/apply.rs` — one submission as one transaction: row dispatch, reference resolution, the structure it reports.
14. `write/sessions.rs` — session rows and the cwd history.
15. `write/turns.rs` — round rows: insert, settle, the interval list.
16. `write/blocks.rs` — block rows, and the round's interval and byte count.
17. `write/artifacts.rs` — the row an oversized output lands.
18. `write/memos.rs` — memo rows.
19. `write/aliases.rs` — alias rows.
20. `write/shared.rs` — the list tail, the session of a round, session anchors and their hash.
21. `delete/mod.rs` — declarations and exports.
22. `delete/sweep.rs` — the one sweep: dead list places and trail entries, rounds, blocks, anchored rows.
23. `delete/rewind.rs` — prune-mode cut (`Target`, `Cut`).
24. `delete/rows.rs` — `delete_rows`: one table, the rows, whatever only they held, then the sweep.
25. `delete/export.rs` — one markdown memo file per session.

## The public surface

1. `Writer::open(path)` — opens or creates the database, starts the writer thread.
2. `Writer::push(submit)` — one transaction; returns one id per row, and the closed rounds' ranges.
3. `Writer::rewind(target)` — cuts a session's list back and sweeps.
4. `Writer::delete_rows(table, ids)` — removes those rows and whatever only they held; returns how many.
5. `Writer::export_memos(session, dir)` — writes this session's memos into `dir`, resolved by the caller.
6. `Writer::close()` — merges the log into the database, closes the connection, ends the writer thread.
7. `ReadPool::open(path)` — builds the pool; the writer has created the database by then.
8. `ReadPool::reader()` — lends one read connection, waiting while every connection is out.
9. `ReadPool::close()` — refuses new lends, closes the idle connections, and returns once every lent one came back.
10. `Reader::query(plan)` — one read plan: sheet, columns, conditions, order, limit; rows out as JSON.
11. `Reader::sessions / session / list / turns / turn / ranges / turn_ranges / request / blocks / block / artifact / artifacts_by_ref / memos / aliases / session_stats` — the named reads, decoded: rows out as JSON; `ranges` is every block interval a session's list covers, `turn_ranges` one round's, `session_stats` a session's list figures as SQL aggregates over those intervals.
12. `Submit`, `Row`, `Ref`, `Table` — one submission, its rows, how a row names another row's id, and what `delete_rows` may remove.
13. `Target`, `Cut` — rewind input and result.
14. `shape::*`, `decode::*` — values and the row decoders, internal to the reader.

Everything else is `pub(crate)` or private.

## Relationships

```text
        api  -- push / rewind / delete_rows / export --> writer thread
        agent -- push rows ---------------------------> writer thread
                                                        |
                                                        v
                                               Store: conn
                                              -> write/*, delete/*
                                                        |
                                                        v
                                            Structure (turn,
                                             its block id ranges,
                                             its compaction mark)
                                                        |
                                                        v
                                            api -> whoever asked

        readers (api, agent) -- ReadPool::reader -> Reader -> JSON rows
                                       ^              |
                                       +-- drop ------+
```

- **Who calls storage**: api (its doors) and the agent side (rows).
- **Who storage calls**: nobody of ours. Clock, paths and numbers arrive as values; only `rusqlite`
  and `serde_json` are used underneath.
- **Who reads**: anyone, through the pool; nobody else opens a connection, writes SQL or decodes a
  stored shape.
- **Who storage does not know**: any front end, the command line, the tools, and config files.
- **Threads**: one writer thread created by `Writer::open`; readers run wherever their caller runs,
  and a lent connection returns to the pool when its `Reader` drops.

## Parts that must stay in step

1. `decode.rs`'s column constants and decoders; decoders read by position.
2. `sessions` column order and `decode::session_meta`.
3. `TURN_COLS`, `turn_from_row`, and `request_meta` columns.
4. `write/blocks.rs`'s insert list and `decode::BLOCK_COLS`.
5. `NewBlock` and `Block`; `NewBlock::landed` converts.
6. `write/blocks.rs`'s interval append and `turns::set_blocks`; one encoding, `decode::encode_blocks`.
7. `shape::Row::Artifact`'s `hash` / `reference`; a citation names content, not a block id.
8. `write/shared.rs::request_hash` and `put_request_meta`; every anchor field in the hash must be stored.
9. `shape::Row` and `write/apply.rs`'s dispatch; a new row is one arm on each side.
10. `delete/rows.rs`'s per-table removals and `delete/mod.rs::sweep`; both use the same survival
    rule.
11. `query::Sheet`'s column map and the schema's columns; a renamed column is one line in both.
12. `pool.rs`'s lend and `Reader`'s drop: the count a lend raises is the count a drop lowers, or the
    pool waits forever.

## Not wired yet

1. `Writer::open` no longer takes the batch size: `config.server.storage.batchTools` has no reader.