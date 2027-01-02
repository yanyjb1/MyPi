// The request half's block write end: one lap's blocks and their artifacts, landed together.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use anyhow::Result;

use crate::server::agent::contract::message::Usage;
use crate::server::agent::contract::types::{Artifact, Block, BlockSink, Kind};
use crate::server::agent::tools::fs::lang;
use crate::server::storage::{BlockKind, Landed, NewBlock, Ref, Row, Submit, Writer};

#[derive(Default)]
struct PenState {
    rows: Vec<Row>,
    at: HashMap<String, usize>,
    blocks: Vec<Block>,
}

// One turn's block writer. Rows are held until the lap ends, so effects can join the same commit.
pub struct Pen {
    writer: Writer,
    turn: i64,
    state: Mutex<PenState>,
}

impl Pen {
    pub fn new(writer: Writer, turn: i64) -> Self {
        Self {
            writer,
            turn,
            state: Mutex::new(PenState::default()),
        }
    }

    // Where a call's result block sits in the next commit.
    pub fn anchor(&self, call_id: &str) -> Option<Ref> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .at
            .get(call_id)
            .map(|index| Ref::Batch(*index))
    }

    // Where the next pushed row sits.
    pub fn len(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .rows
            .len()
    }

    pub fn push(&self, rows: Vec<Row>) {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .rows
            .extend(rows);
    }

    // Drop the request blocks of calls that never ran; nothing refers to them yet.
    pub fn drop_calls(&self, ids: &std::collections::BTreeSet<String>) {
        if ids.is_empty() {
            return;
        }
        let named = |call_id: &Option<String>| call_id.as_ref().is_some_and(|id| ids.contains(id));
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let PenState { rows, at, blocks } = &mut *st;
        rows.retain(|row| match row {
            Row::Block { block, .. } => {
                !(block.kind == BlockKind::ToolRequest && named(&block.call_id))
            }
            _ => true,
        });
        at.clear();
        for (index, row) in rows.iter().enumerate() {
            if let Row::Block { block, .. } = row
                && block.kind == BlockKind::ToolRequest
                && let Some(id) = &block.call_id
            {
                at.insert(id.clone(), index);
            }
        }
        blocks.retain(|block| !(block.kind == Kind::ToolRequest && named(&block.call_id)));
    }

    // Write everything held so far as one submission; each returned block carries its assigned id.
    pub fn flush(&self) -> Result<(Landed, Vec<(i64, Block)>)> {
        let state = std::mem::take(&mut *self.state.lock().unwrap_or_else(|e| e.into_inner()));
        if state.rows.is_empty() {
            return Ok((Landed::default(), Vec::new()));
        }
        let block_positions: Vec<usize> = state
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| matches!(row, Row::Block { .. }).then_some(i))
            .collect();
        let landed = self.writer.push(Submit { rows: state.rows })?;
        let blocks = block_positions
            .into_iter()
            .zip(state.blocks)
            .map(|(at, block)| (landed.ids.get(at).copied().unwrap_or(0), block))
            .collect();
        Ok((landed, blocks))
    }
}

impl BlockSink for Pen {
    fn land(&self, block: Block, artifact: Option<Artifact>) -> Result<()> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let at = st.rows.len();
        if let Some(call_id) = block.call_id.clone() {
            st.at.insert(call_id, at);
        }
        st.blocks.push(block.clone());
        st.rows.push(Row::Block {
            turn: Ref::Known(self.turn),
            block: land(block),
        });
        if let Some(artifact) = artifact {
            st.rows.push(Row::Artifact {
                block: Ref::Batch(at),
                name: artifact.name,
                content: artifact.content,
                hash: artifact.hash,
                reference: artifact.reference,
            });
        }
        Ok(())
    }
}

pub(super) fn with_usage(mut block: NewBlock, usage: Option<Usage>) -> NewBlock {
    if let Some(u) = usage {
        block.usage_total = Some(u.prompt + u.completion);
        block.usage_prompt = Some(u.prompt);
        block.usage_completion = Some(u.completion);
        block.usage_cached = Some(u.cached);
        block.usage_cache_write = Some(u.cache_write);
        block.usage_reasoning = Some(u.reasoning);
    }
    block
}

// The request half's block as a storage row.
fn land(block: Block) -> NewBlock {
    let memo = if matches!(block.kind, Kind::Assistant | Kind::Reasoning) && block.memo.is_none() {
        block.content.as_deref().and_then(prose)
    } else {
        block.memo
    };
    with_usage(
        NewBlock {
            kind: kind(block.kind),
            content: block.content,
            call_id: block.call_id,
            name: block.name,
            args: block.args,
            intent: block.intent,
            first: block.first,
            ok: block
                .ok
                .map(|items| serde_json::to_value(&items).expect("item outcomes always serialize")),
            result: block.result,
            memo,
            duration_ms: block.duration_ms.map(|ms| ms as i64),
            ts: block.ts,
            images: block.images.map(|parts| {
                serde_json::to_string(&parts).expect("result images always serialize")
            }),
            ..NewBlock::default()
        },
        block.usage,
    )
}

fn kind(kind: Kind) -> BlockKind {
    match kind {
        Kind::Assistant => BlockKind::Assistant,
        Kind::Reasoning => BlockKind::Reasoning,
        Kind::ToolRequest => BlockKind::ToolRequest,
        Kind::ToolResult => BlockKind::ToolResult,
    }
}

// The fenced code inside one piece of prose, stained as a memo payload.
pub(super) fn prose(text: &str) -> Option<String> {
    lang::code_memo(Path::new("prose.md"), text)
}
