// The single writer thread: `Writer` is a cloneable handle; one background thread owns the SQLite write connection and serves queued jobs sequentially.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::delete::rewind::Target;
use super::schema;
use super::shape::{Landed, Submit, Table};
use super::write::apply::{UsageChange, apply};

// What the writer thread owns: the write connection.
pub(crate) struct Store {
    pub(crate) conn: Connection,
}

impl Store {
    fn new(conn: Connection) -> Self {
        Self { conn }
    }

    // Reclaim freed pages only when fragmentation is meaningful, then truncate the WAL sidecar.
    pub(crate) fn shut(self) -> Result<()> {
        let freelist: i64 = self
            .conn
            .query_row("PRAGMA freelist_count", [], |r| r.get(0))
            .unwrap_or(0);
        let pages: i64 = self
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap_or(0);
        let page_size: i64 = self
            .conn
            .query_row("PRAGMA page_size", [], |r| r.get(0))
            .unwrap_or(4096);
        let free_bytes = freelist.saturating_mul(page_size);
        if free_bytes >= 4 * 1024 * 1024 || (pages > 0 && freelist.saturating_mul(10) >= pages) {
            self.conn.execute_batch("VACUUM;")?;
        }
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        self.conn.close().map_err(|(_, e)| anyhow::Error::from(e))
    }
}

// Monotonic counters bumped after commits so usage caches stay coherent without re-scanning history.
#[derive(Clone, Default)]
struct UsageEpochs {
    struct_epoch: Arc<AtomicU64>,
    usage_epoch: Arc<AtomicU64>,
}

impl UsageEpochs {
    fn load(&self) -> (u64, u64) {
        (
            self.struct_epoch.load(Ordering::Acquire),
            self.usage_epoch.load(Ordering::Acquire),
        )
    }

    fn bump_append(&self) {
        self.usage_epoch.fetch_add(1, Ordering::Release);
    }

    fn bump_structural(&self) {
        self.struct_epoch.fetch_add(1, Ordering::Release);
        self.usage_epoch.fetch_add(1, Ordering::Release);
    }
}

enum What {
    Submit(Submit),
    Rewind(Target),
    DeleteRows(Table, Vec<i64>),
    Export { session: i64, dir: PathBuf },
    Close,
}

enum Answer {
    Landed(Landed),
    Done,
    Session(i64),
    Rows(usize),
    Export(Option<PathBuf>),
}

impl Answer {
    fn name(&self) -> &'static str {
        match self {
            Answer::Landed(_) => "landed",
            Answer::Done => "done",
            Answer::Session(_) => "session",
            Answer::Rows(_) => "rows",
            Answer::Export(_) => "export",
        }
    }
}

struct Job {
    what: What,
    back: Sender<Result<Answer>>,
}

// The write door, as a handle.
#[derive(Clone)]
pub struct Writer {
    jobs: Sender<Job>,
    epochs: UsageEpochs,
}

impl Writer {
    // Open the database and start the writer thread. The layout is checked before the thread starts.
    pub fn open(path: &Path) -> Result<Writer> {
        let store = Store::new(schema::prepare(path)?);
        let epochs = UsageEpochs::default();
        let thread_epochs = epochs.clone();
        let (jobs, work) = mpsc::channel();
        std::thread::Builder::new()
            .name("storage-writer".to_string())
            .spawn(move || run_loop(work, store, thread_epochs))
            .context("cannot start the writer thread")?;
        Ok(Writer { jobs, epochs })
    }

    // Current `(struct_epoch, usage_epoch)` pair for cache validation.
    pub fn usage_epochs(&self) -> (u64, u64) {
        self.epochs.load()
    }

    // Hand one thing over, and wait for what landed.
    pub fn push(&self, submit: Submit) -> Result<Landed> {
        match self.call(What::Submit(submit))? {
            Answer::Landed(landed) => Ok(landed),
            other => anyhow::bail!("the writer answered `{}` to a submit", other.name()),
        }
    }

    // Cut a session's list before the picked block, pruning in place or forking a new branch.
    pub fn rewind(&self, target: Target) -> Result<i64> {
        match self.call(What::Rewind(target))? {
            Answer::Session(id) => Ok(id),
            other => anyhow::bail!("the writer answered `{}` to a rewind", other.name()),
        }
    }

    // Delete rows of one table, with whatever only they held; returns how many went.
    pub fn delete_rows(&self, table: Table, ids: &[i64]) -> Result<usize> {
        match self.call(What::DeleteRows(table, ids.to_vec()))? {
            Answer::Rows(n) => Ok(n),
            other => anyhow::bail!("the writer answered `{}` to a row delete", other.name()),
        }
    }

    // Write this session's memos into `dir`; `None` = nothing to export.
    pub fn export_memos(&self, session: i64, dir: &Path) -> Result<Option<PathBuf>> {
        match self.call(What::Export {
            session,
            dir: dir.to_path_buf(),
        })? {
            Answer::Export(path) => Ok(path),
            other => anyhow::bail!("the writer answered `{}` to an export", other.name()),
        }
    }

    // Close the database: the writer thread ends and its connection goes with it.
    pub fn close(&self) -> Result<()> {
        match self.call(What::Close)? {
            Answer::Done => Ok(()),
            other => anyhow::bail!("the writer answered `{}` to a close", other.name()),
        }
    }

    // One round trip: hand the job over, wait for the answer.
    fn call(&self, what: What) -> Result<Answer> {
        let (back, answer) = mpsc::channel();
        self.jobs
            .send(Job { what, back })
            .context("the writer thread is gone")?;
        answer.recv().context("the writer thread is gone")?
    }
}

// Serve jobs sequentially on the dedicated writer thread until Close or all handles drop.
fn run_loop(work: Receiver<Job>, mut store: Store, epochs: UsageEpochs) {
    while let Ok(job) = work.recv() {
        let answer = match job.what {
            What::Close => {
                // The thread ends here: the connection closes with it.
                let answer = store.shut();
                let _ = job.back.send(answer.map(|()| Answer::Done));
                return;
            }
            What::Submit(submit) => apply(&mut store.conn, submit).map(|(landed, change)| {
                match change {
                    UsageChange::None => {}
                    UsageChange::Append => epochs.bump_append(),
                    UsageChange::Structural => epochs.bump_structural(),
                }
                Answer::Landed(landed)
            }),
            What::Rewind(target) => store.rewind(target).map(|id| {
                epochs.bump_structural();
                Answer::Session(id)
            }),
            What::DeleteRows(table, ids) => store.delete_rows(table, &ids).map(|n| {
                if n > 0 {
                    epochs.bump_structural();
                }
                Answer::Rows(n)
            }),
            What::Export { session, dir } => store.export_memos(session, &dir).map(Answer::Export),
        };
        let _ = job.back.send(answer);
    }
}
