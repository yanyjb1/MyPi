// The read pool: a bounded set of read-only connections, lent out and returned when a reader drops.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags};

use super::reader::Reader;

// Connections a process keeps: one writer means more readers buy nothing.
const CAP: usize = 4;

// Per-connection page cache in KiB, and the memory map the kernel pages for a read scan.
const CACHE_KIB: i64 = -2000;
const MMAP_BYTES: i64 = 8_388_608;

// How long shutdown waits for lent readers to return before giving up.
const CLOSE_WAIT: Duration = Duration::from_secs(5);

// Prepared statements kept per connection: the fixed queries of the named accessors.
const CACHED: usize = 32;

// The pool as a handle; every holder shares the one set of connections.
#[derive(Clone)]
pub struct ReadPool {
    inner: Arc<Pool>,
}

struct Pool {
    path: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    idle: Vec<Connection>,
    live: usize,  // connections alive: idle plus lent
    closed: bool, // shutting: no new lends
}

impl ReadPool {
    // One pool per database path; the writer has created the file by now.
    pub fn open(path: &Path) -> Result<ReadPool> {
        Ok(ReadPool {
            inner: Arc::new(Pool {
                path: path.to_path_buf(),
                state: Mutex::new(State::default()),
                changed: Condvar::new(),
            }),
        })
    }

    // Lend one connection, waiting while every one of them is out.
    pub fn reader(&self) -> Result<Reader> {
        let mut state = self.lock();
        loop {
            if state.closed {
                bail!("the database is closing");
            }
            if let Some(conn) = state.idle.pop() {
                return Ok(Reader::new(conn, self.clone()));
            }
            if state.live < CAP {
                state.live += 1;
                drop(state);
                match open(&self.inner.path) {
                    Ok(conn) => return Ok(Reader::new(conn, self.clone())),
                    Err(e) => {
                        let mut state = self.lock();
                        state.live -= 1;
                        self.inner.changed.notify_all();
                        return Err(e);
                    }
                }
            }
            state = self
                .inner
                .changed
                .wait(state)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    // Shut: no new lends, the idle connections close now, a lent one closes as it comes back.
    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        let idle = std::mem::take(&mut state.idle);
        state.live -= idle.len();
        self.inner.changed.notify_all();
        drop(idle);
        let deadline = Instant::now() + CLOSE_WAIT;
        while state.live > 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                crate::platform::log::warn(
                    "storage",
                    format!(
                        "read pool close timed out with {} reader(s) still lent",
                        state.live
                    ),
                );
                break;
            }
            let (next, _) = self
                .inner
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|e| e.into_inner());
            state = next;
        }
    }

    // A dropped reader's connection: back to the idle set, or closed once the pool is shut.
    pub(super) fn take_back(&self, conn: Connection) {
        let mut state = self.lock();
        if state.closed {
            state.live -= 1;
            self.inner.changed.notify_all();
            drop(state);
            return;
        }
        state.idle.push(conn);
        self.inner.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

// A read-only connection: the WAL and the database file both exist by now.
fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("cannot open database {}", path.display()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "cache_size", CACHE_KIB)?;
    conn.pragma_update(None, "mmap_size", MMAP_BYTES)?;
    conn.set_prepared_statement_cache_capacity(CACHED);
    Ok(conn)
}
