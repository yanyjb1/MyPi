// Shared concurrency pool capping simultaneously active IPC sessions across all branches.

use std::sync::{Arc, Condvar, Mutex};

// Counting semaphore shared by every branch in an experiment.
#[derive(Clone)]
pub(crate) struct Pool {
    inner: Arc<Inner>,
}

struct Inner {
    limit: usize,
    active: Mutex<usize>,
    ready: Condvar,
}

pub(crate) struct Permit {
    inner: Arc<Inner>,
}

impl Pool {
    pub(crate) fn new(limit: usize) -> Self {
        let limit = limit.max(1);
        Pool {
            inner: Arc::new(Inner {
                limit,
                active: Mutex::new(0),
                ready: Condvar::new(),
            }),
        }
    }

    // Block until a slot is free, returning a RAII permit that releases on drop.
    pub(crate) fn acquire(&self) -> Permit {
        let mut active = self.inner.active.lock().unwrap_or_else(|e| e.into_inner());
        while *active >= self.inner.limit {
            active = self
                .inner
                .ready
                .wait(active)
                .unwrap_or_else(|e| e.into_inner());
        }
        *active += 1;
        Permit {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut active = self.inner.active.lock().unwrap_or_else(|e| e.into_inner());
        *active = active.saturating_sub(1);
        self.inner.ready.notify_one();
    }
}
