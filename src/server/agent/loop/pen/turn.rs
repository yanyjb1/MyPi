// The rows one turn opens and closes with.

use std::path::Path;

use anyhow::Result;

use crate::server::agent::contract::message::Message as Stored;
use crate::server::agent::contract::types::{Borrow, Stop, Usage};
use crate::server::agent::r#loop::session::Retention;
use crate::server::storage::{BlockKind, NewBlock, Ref, Row, Structure, Submit, Writer};

// How a turn opens.
#[derive(Clone)]
pub enum Start {
    User {
        prefix: Option<String>,
        text: String,
        suffix: Option<String>,
    },
    Compact {
        retention: Option<Retention>,
        // The rendered instruction; the round keeps it as its own record of this compaction.
        instruction: String,
    },
    Wake {
        text: String,
    },
}

fn text_block(
    kind: BlockKind,
    prefix: Option<String>,
    text: String,
    suffix: Option<String>,
) -> NewBlock {
    NewBlock {
        kind,
        content: Some(text),
        prefix,
        suffix,
        ts: Some(crate::platform::time::now_stamp()),
        ..NewBlock::default()
    }
}

// Open one turn: its row, its list place, its working directory, and its opening block when it has one. A compaction opens with no block: its instruction and its summary land together when it finishes, so a compaction that fails leaves nothing for the next request to read.
pub fn open(
    w: &Writer,
    session: i64,
    start: Start,
    cwd: &Path,
    model: Option<(String, String)>,
) -> Result<(i64, Option<(i64, Stored)>)> {
    let (book, message) = match start {
        Start::User {
            prefix,
            text,
            suffix,
        } => (
            Some(text_block(
                BlockKind::User,
                prefix.clone(),
                text.clone(),
                suffix.clone(),
            )),
            Some(Stored::User {
                prefix,
                content: text,
                suffix,
            }),
        ),
        Start::Compact { .. } => (None, None),
        Start::Wake { text } => (
            Some(text_block(BlockKind::Wake, None, text.clone(), None)),
            Some(Stored::User {
                prefix: None,
                content: text,
                suffix: None,
            }),
        ),
    };
    let mut rows = vec![Row::Turn {
        stop_reason: None,
        model,
    }];
    let has_block = book.is_some();
    if let Some(block) = book {
        rows.push(Row::Block {
            turn: Ref::Batch(0),
            block,
        });
    }
    rows.push(Row::List {
        session,
        turn: Ref::Batch(0),
    });
    rows.push(Row::Cwd {
        session,
        turn: Ref::Batch(0),
        cwd: cwd.to_string_lossy().into_owned(),
    });
    let landed = w.push(Submit { rows })?;
    let turn = landed
        .ids
        .first()
        .copied()
        .filter(|id| *id > 0)
        .ok_or_else(|| anyhow::anyhow!("the writer opened no turn"))?;
    let opening = message.map(|msg| {
        let block = if has_block {
            landed.ids.get(1).copied().unwrap_or(0)
        } else {
            0
        };
        (block, msg)
    });
    Ok((turn, opening))
}

// Append one user or wake block to a running turn and return its id and cached message shape.
pub fn append(
    w: &Writer,
    turn: i64,
    kind: BlockKind,
    prefix: Option<String>,
    text: String,
    suffix: Option<String>,
) -> Result<(i64, Stored)> {
    let block = text_block(kind, prefix.clone(), text.clone(), suffix.clone());
    let landed = w.push(Submit {
        rows: vec![Row::Block {
            turn: Ref::Known(turn),
            block,
        }],
    })?;
    let block_id = landed.ids.first().copied().unwrap_or(0);
    Ok((
        block_id,
        Stored::User {
            prefix,
            content: text,
            suffix,
        },
    ))
}

// Land a finished compaction in one submission: the instruction it sent, its summary, the rounds it borrowed back, and the mark that makes this round the start of the history. Either all of it lands or none does, so a compaction that breaks leaves no trace.
pub fn land_compaction(
    w: &Writer,
    session: i64,
    turn: i64,
    instruction: String,
    text: String,
    usage: Usage,
    borrows: &[Borrow],
) -> Result<()> {
    let memo = super::blocks::prose(&text);
    let mut summary = text_block(BlockKind::Assistant, None, text, None);
    summary.memo = memo;
    let mut rows = vec![
        Row::Block {
            turn: Ref::Known(turn),
            block: text_block(BlockKind::User, None, instruction, None),
        },
        Row::Block {
            turn: Ref::Known(turn),
            block: super::blocks::with_usage(summary, Some(usage)),
        },
    ];
    for borrow in borrows {
        let at = rows.len();
        rows.push(Row::Turn {
            stop_reason: Some("borrowed".to_string()),
            model: None,
        });
        rows.push(Row::Borrow {
            turn: Ref::Batch(at),
            ranges: borrow.ranges.clone(),
        });
        rows.push(Row::List {
            session,
            turn: Ref::Batch(at),
        });
    }
    rows.push(Row::Compact {
        session,
        turn: Ref::Known(turn),
    });
    w.push(Submit { rows })?;
    Ok(())
}

// Close one turn and lower the archive's prompt baseline; the closed ranges come back for the live line, so the receipt travels the same queue as everything else this turn said.
pub fn settle(
    w: &Writer,
    turn: i64,
    stop: Stop,
    baseline: Option<u64>,
    meta: Option<i64>,
) -> Result<Option<Structure>> {
    let mut rows = vec![Row::Settle {
        turn: Ref::Known(turn),
        stop_reason: Some(stop.as_str().to_string()),
    }];
    if let (Some(meta), Some(prompt)) = (meta, baseline.filter(|p| *p > 0)) {
        rows.push(Row::Baseline {
            request: Ref::Known(meta),
            prompt,
        });
    }
    Ok(w.push(Submit { rows })?.pieces.into_iter().next())
}
