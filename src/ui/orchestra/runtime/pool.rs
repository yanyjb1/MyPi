// Shared lazy worker pool: bounds active OS threads to `concurrency` and reuses one IPC connection per worker across all branches and tasks.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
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
        let mut wrapped: Vec<Job> = Vec::with_capacity(jobs.len());
        for job in jobs {
            let (tx, rx) = mpsc::channel();
            receivers.push(rx);
            wrapped.push(Box::new(move |conn| {
                let _ = tx.send(job(conn));
            }));
        }
        self.enqueue_and_spawn(wrapped, label)?;

        let mut out = Vec::with_capacity(receivers.len());
        for rx in receivers {
            match rx.recv() {
                Ok(res) => out.push(res?),
                Err(_) => bail!("{label} worker panicked"),
            }
        }
        Ok(out)
    }

    // Enqueue a batch of jobs and deliver each completed result to `on_item` immediately as it finishes.
    // On the first error, unstarted jobs in this batch are skipped while already-finished items are still delivered.
    pub(crate) fn execute_stream<T, F, H>(
        &self,
        jobs: Vec<F>,
        label: &str,
        mut on_item: H,
    ) -> Result<()>
    where
        T: Send + 'static,
        F: FnOnce(&mut WorkerConn) -> Result<T> + Send + 'static,
        H: FnMut(T) -> Result<()>,
    {
        let total = jobs.len();
        if total == 0 {
            return Ok(());
        }

        let aborted = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let mut wrapped: Vec<Job> = Vec::with_capacity(total);
        for job in jobs {
            let tx = tx.clone();
            let aborted = Arc::clone(&aborted);
            wrapped.push(Box::new(move |conn| {
                if aborted.load(Ordering::Acquire) {
                    let _ = tx.send(Ok(None));
                    return;
                }
                let _ = tx.send(job(conn).map(Some));
            }));
        }
        drop(tx);
        self.enqueue_and_spawn(wrapped, label)?;

        let mut first_err: Option<anyhow::Error> = None;
        let mut sink_failed = false;
        for _ in 0..total {
            let step: Result<()> = match rx.recv() {
                Ok(Ok(Some(item))) => {
                    if sink_failed {
                        Ok(())
                    } else {
                        let res = on_item(item);
                        if res.is_err() {
                            sink_failed = true;
                        }
                        res
                    }
                }
                Ok(Ok(None)) => Ok(()),
                Ok(Err(e)) => Err(e),
                Err(_) => Err(anyhow::anyhow!("{label} worker panicked")),
            };
            if let Err(e) = step {
                aborted.store(true, Ordering::Release);
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
        if let Some(e) = first_err {
            return Err(e);
        }
        Ok(())
    }

    fn enqueue_and_spawn(&self, jobs: Vec<Job>, label: &str) -> Result<()> {
        let mut to_spawn = 0usize;
        {
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.closed {
                bail!("{label} worker pool is shut down");
            }
            for job in jobs {
                state.queue.push_back(job);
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
        Ok(())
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
