//! One job on the writer's queue: what to do, and where the answer goes.

use std::sync::mpsc::Sender;

use anyhow::Result;

use super::super::delete::rewind::Target;
use super::super::shape::{Landed, Submit, Table};

/// What the writer is asked to do.
pub(crate) enum What {
    /// Land something: now, or at the batch's end.
    Submit(Submit),

    /// Cut a session's list back to the picked block.
    Rewind(Target),

    /// Delete rows of one table, then sweep.
    DeleteRows(Table, Vec<i64>),

    /// Write this session's memos into the folder the caller resolved.
    Export {
        session: i64,
        dir: std::path::PathBuf,
    },

    /// Shut the connection; the writer thread ends with it.
    Close,
}

/// What the writer answers with.
pub(crate) enum Answer {
    /// What one submission landed.
    Landed(Landed),

    /// The job left nothing to hand back.
    Done,

    /// The session id produced or retained by a rewind.
    Session(i64),

    /// How many rows the delete removed.
    Rows(usize),

    /// Where the export landed (`None` = nothing to export).
    Export(Option<std::path::PathBuf>),
}

impl Answer {
    /// The answer's name, for the message when a caller expected another kind.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Answer::Landed(_) => "landed",
            Answer::Done => "done",
            Answer::Session(_) => "session",
            Answer::Rows(_) => "rows",
            Answer::Export(_) => "export",
        }
    }
}

/// One job: what to do, plus the channel the answer goes back on.
pub(crate) struct Job {
    pub(crate) what: What,
    pub(crate) back: Sender<Result<Answer>>,
}
