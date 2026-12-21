// Shared lazy worker pool: bounds active OS threads to `concurrency` and reuses one IPC connection per worker across all branches and tasks.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::JoinHandle;

use anyhow::{Result, bail};

use crate::ipc::endpoint::Endpoint;

use super::driver::WorkerConn;

type Job = Box<dyn FnOnce(&mut WorkerConn) + Send + 'static>;

#[derive(Clone)]
pub(crate) struct Pool {
    inner: Arc<Inner>,
}

struct Inner {
    limit: usize,
    endpoint: Endpoint,
    state: Mutex<State>,
    ready: Condvar,
}

struct State {
    queue: VecDeque<Job>,
    idle: usize,
    spawned: usize,
    closed: bool,
    handles: Vec<JoinHandle<()>>,
}

impl Pool {
    pub(crate) fn new(endpoint: Endpoint, limit: usize) -> Self {
        let limit = limit.max(1);
        Pool {
            inner: Arc::new(Inner {
                limit,
                endpoint,
                state: Mutex::new(State {
                    queue: VecDeque::new(),
                    idle: 0,
                    spawned: 0,
                    closed: false,
                    handles: Vec::new(),
                }),
                ready: Condvar::new(),
            }),
        }
    }

// Enqueue a batch of jobs, spawn workers lazily up to `limit`, and collect results in input order; waiting jobs sit in the queue with zero extra threads.
    pub(crate) fn execute_batch<T, F>(&self, jobs: Vec<F>, label: &str) -> Result<Vec<T>>
    where
        T: Send + 'static,
        F: FnOnce(&mut WorkerConn) -> Result<T> + Send + 'static,
    {
        if jobs.is_empty() {
            return Ok(Vec::new());
        }

        let mut receivers = Vec::with_capacity(jobs.len());
        let mut to_spawn = 0usize;

        {
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.closed {
                bail!("{label} worker pool is shut down");
            }
            for job in jobs {
                let (tx, rx) = mpsc::channel();
                receivers.push(rx);
                state.queue.push_back(Box::new(move |conn| {
                    let _ = tx.send(job(conn));
                }));
            }
            let demand = state.queue.len();
            if demand > state.idle && state.spawned < self.inner.limit {
                let need = demand - state.idle;
                let avail = self.inner.limit - state.spawned;
                to_spawn = need.min(avail);
                state.spawned += to_spawn;
            }
            self.inner.ready.notify_all();
        }

        if to_spawn > 0 {
            let mut spawned_handles = Vec::with_capacity(to_spawn);
            for _ in 0..to_spawn {
                let inner = Arc::clone(&self.inner);
                let handle = std::thread::Builder::new()
                    .name("orchestra-worker".to_string())
                    .spawn(move || worker_loop(inner));
                match handle {
                    Ok(h) => spawned_handles.push(h),
                    Err(e) => {
                        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
                        state.spawned = state.spawned.saturating_sub(1);
                        state.handles.extend(spawned_handles);
                        bail!("failed to spawn {label} worker thread: {e}");
                    }
                }
            }
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            state.handles.extend(spawned_handles);
        }

        let mut out = Vec::with_capacity(receivers.len());
        for rx in receivers {
            match rx.recv() {
                Ok(res) => out.push(res?),
                Err(_) => bail!("{label} worker panicked"),
            }
        }
        Ok(out)
    }

    // Stop accepting jobs, wake all workers, and join them so reused IPC connections close cleanly.
    pub(crate) fn shutdown(&self) {
        let handles = {
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            state.closed = true;
            state.queue.clear();
            self.inner.ready.notify_all();
            std::mem::take(&mut state.handles)
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

fn worker_loop(inner: Arc<Inner>) {
    let mut conn = WorkerConn::new(inner.endpoint.clone());
    loop {
        let job = {
            let mut state = inner.state.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(job) = state.queue.pop_front() {
                    break job;
                }
                if state.closed {
                    return;
                }
                state.idle += 1;
                state = inner.ready.wait(state).unwrap_or_else(|e| e.into_inner());
                state.idle = state.idle.saturating_sub(1);
            }
        };
        job(&mut conn);
    }
}
