// Flat session-tree reads: root lookup, descendant listing, and per-branch linear structures without server-side tree assembly.

use std::collections::{HashSet, VecDeque};

use anyhow::Result;
use rusqlite::OptionalExtension;
use serde_json::{Value, json};

use super::decode::parse_blocks;
use super::reader::Reader;

impl Reader {
    // Walk `sessions.parent` up to the root session id, guarding against cycles.
    pub fn tree_root(&self, session: i64) -> Result<i64> {
        let mut current = session;
        let mut seen = HashSet::new();
        seen.insert(current);
        let mut stmt = self
            .conn()
            .prepare_cached("SELECT parent FROM sessions WHERE id = ?1")?;
        while let Some(parent) = stmt
            .query_row([current], |r| r.get::<_, Option<i64>>(0))
            .optional()?
            .flatten()
        {
            if !seen.insert(parent) {
                break;
            }
            current = parent;
        }
        Ok(current)
    }

    // Collect every branch id in the subtree rooted at `root`, including `root` itself.
    pub fn tree_descendants(&self, root: i64) -> Result<Vec<i64>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        seen.insert(root);
        queue.push_back(root);
        let mut stmt = self
            .conn()
            .prepare_cached("SELECT id FROM sessions WHERE parent = ?1 ORDER BY id")?;
        while let Some(id) = queue.pop_front() {
            out.push(id);
            let children: Vec<i64> = stmt
                .query_map([id], |r| r.get::<_, i64>(0))?
                .collect::<rusqlite::Result<_>>()?;
            for child in children {
                if seen.insert(child) {
                    queue.push_back(child);
                }
            }
        }
        Ok(out)
    }

    // Read every branch sharing the same root as `session` as a flat array of linear structures.
    pub fn tree_branches(&self, session: i64) -> Result<Vec<Value>> {
        let root = self.tree_root(session)?;
        let ids = self.tree_descendants(root)?;
        let mut meta_stmt = self.conn().prepare_cached(
            "SELECT sessions.id, sessions.parent, s.last_ts
               FROM sessions
               LEFT JOIN session_stats s ON s.session_id = sessions.id
              WHERE sessions.id = ?1",
        )?;
        let mut turn_stmt = self.conn().prepare_cached(
            "SELECT st.turn_id, t.blocks, st.is_compaction
               FROM session_turns st
               JOIN turns t ON t.turn_id = st.turn_id
              WHERE st.session_id = ?1
                AND COALESCE(t.stop_reason, '') != 'borrowed'
              ORDER BY st.idx",
        )?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let Some((branch_id, parent, last_ts)) = meta_stmt
                .query_row([id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                    ))
                })
                .optional()?
            else {
                continue;
            };
            let rows = turn_stmt.query_map([branch_id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? != 0,
                ))
            })?;
            let mut structure = Vec::new();
            for row in rows {
                let (turn_id, raw_blocks, compact) = row?;
                let ranges = parse_blocks(&raw_blocks)?;
                structure.push(json!({
                    "turn": turn_id,
                    "ranges": ranges,
                    "compact": compact,
                }));
            }
            out.push(json!({
                "id": branch_id,
                "parent": parent,
                "last_ts": last_ts,
                "structure": structure,
            }));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::delete::rewind::Target;
    use super::super::pool::ReadPool;
    use super::super::shape::{BlockKind, NewBlock, Ref, Row, Submit, Table};
    use super::super::writer::Writer;

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_db() -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mypi-branch-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("test.db")
    }

    fn user_block(text: &str, ts: &str) -> NewBlock {
        NewBlock {
            kind: BlockKind::User,
            content: Some(text.to_string()),
            ts: Some(ts.to_string()),
            ..Default::default()
        }
    }

    fn assistant_block(text: &str, ts: &str) -> NewBlock {
        NewBlock {
            kind: BlockKind::Assistant,
            content: Some(text.to_string()),
            ts: Some(ts.to_string()),
            ..Default::default()
        }
    }

    fn seed_two_turns(writer: &Writer) -> (i64, i64, i64, Vec<i64>) {
        let s = writer
            .push(Submit {
                rows: vec![Row::Session {
                    started_at: "2026-01-01T00:00:00Z".into(),
                    cwd: "/tmp".into(),
                    model: Some(("p".into(), "m".into())),
                    name: Some("root".into()),
                    anchor: None,
                    meta: None,
                    parent: None,
                }],
            })
            .unwrap()
            .ids[0];
        let l1 = writer
            .push(Submit {
                rows: vec![
                    Row::Turn {
                        stop_reason: Some("stop".into()),
                        model: Some(("p".into(), "m".into())),
                    },
                    Row::List {
                        session: s,
                        turn: Ref::Batch(0),
                    },
                    Row::Block {
                        turn: Ref::Batch(0),
                        block: user_block("u1", "2026-01-01T00:00:01Z"),
                    },
                    Row::Block {
                        turn: Ref::Batch(0),
                        block: assistant_block("a1", "2026-01-01T00:00:02Z"),
                    },
                    Row::Cwd {
                        session: s,
                        turn: Ref::Batch(0),
                        cwd: "/tmp".into(),
                    },
                ],
            })
            .unwrap();
        let l2 = writer
            .push(Submit {
                rows: vec![
                    Row::Turn {
                        stop_reason: Some("stop".into()),
                        model: Some(("p".into(), "m".into())),
                    },
                    Row::List {
                        session: s,
                        turn: Ref::Batch(0),
                    },
                    Row::Block {
                        turn: Ref::Batch(0),
                        block: user_block("u2", "2026-01-01T00:00:03Z"),
                    },
                    Row::Block {
                        turn: Ref::Batch(0),
                        block: assistant_block("a2", "2026-01-01T00:00:04Z"),
                    },
                ],
            })
            .unwrap();
        (s, l1.ids[0], l2.ids[0], vec![l1.ids[2], l1.ids[3], l2.ids[2], l2.ids[3]])
    }

    #[test]
    fn fork_rewind_copies_prefix_and_shares_blocks() {
        let db = temp_db();
        let writer = Writer::open(&db).unwrap();
        let pool = ReadPool::open(&db).unwrap();
        let (root, _t1, t2, blocks) = seed_two_turns(&writer);

        // Fork at u2 (first block of turn 2): new branch keeps turn 1 only, root stays untouched.
        let branch = writer
            .rewind(Target {
                session: root,
                turn: t2,
                block: blocks[2],
                prune: false,
            })
            .unwrap();
        assert_ne!(branch, root);

        let reader = pool.reader().unwrap();
        let meta = reader.session(branch).unwrap().unwrap();
        assert_eq!(meta["parent"].as_i64(), Some(root));
        assert_eq!(reader.ranges(root).unwrap(), vec![[blocks[0], blocks[1]], [blocks[2], blocks[3]]]);
        assert_eq!(reader.ranges(branch).unwrap(), vec![[blocks[0], blocks[1]]]);

        // Turns are independent rows even though blocks are shared.
        let root_turns = reader.turns(root).unwrap();
        let branch_turns = reader.turns(branch).unwrap();
        assert_eq!(branch_turns.len(), 1);
        assert_ne!(root_turns[0]["turn_id"], branch_turns[0]["turn_id"]);

        // Flat tree_branches includes both root and branch.
        let tree = reader.tree_branches(branch).unwrap();
        assert_eq!(tree.len(), 2);
        assert_eq!(reader.tree_root(branch).unwrap(), root);
        assert_eq!(reader.tree_descendants(root).unwrap(), vec![root, branch]);
        drop(reader);

        // Deleting root alone must NOT sweep blocks still referenced by branch.
        writer.delete_rows(Table::Sessions, &[root]).unwrap();
        let reader = pool.reader().unwrap();
        assert!(reader.block(blocks[0]).unwrap().is_some());
        assert!(reader.block(blocks[1]).unwrap().is_some());
        assert!(reader.block(blocks[2]).unwrap().is_none());
        drop(reader);

        // Deleting the last branch sweeps the remaining shared blocks.
        writer.delete_rows(Table::Sessions, &[branch]).unwrap();
        let reader = pool.reader().unwrap();
        assert!(reader.block(blocks[0]).unwrap().is_none());
        drop(reader);
        writer.close().unwrap();
        let _ = std::fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn root_fork_and_prune_at_first_block() {
        let db = temp_db();
        let writer = Writer::open(&db).unwrap();
        let pool = ReadPool::open(&db).unwrap();
        let (root, t1, _t2, blocks) = seed_two_turns(&writer);

        // Fork at first block produces an empty-history root-fork branch.
        let empty_branch = writer
            .rewind(Target {
                session: root,
                turn: t1,
                block: blocks[0],
                prune: false,
            })
            .unwrap();
        let reader = pool.reader().unwrap();
        assert!(reader.turns(empty_branch).unwrap().is_empty());
        assert_eq!(reader.session(empty_branch).unwrap().unwrap()["parent"].as_i64(), Some(root));
        drop(reader);

        // Prune at first block drops every turn in the session.
        let same = writer
            .rewind(Target {
                session: root,
                turn: t1,
                block: blocks[0],
                prune: true,
            })
            .unwrap();
        assert_eq!(same, root);
        let reader = pool.reader().unwrap();
        assert!(reader.turns(root).unwrap().is_empty());
        assert!(reader.block(blocks[0]).unwrap().is_none());
        drop(reader);
        writer.close().unwrap();
        let _ = std::fs::remove_dir_all(db.parent().unwrap());
    }
}
