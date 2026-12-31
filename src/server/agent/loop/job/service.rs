// The job service one session holds, and the factory that builds them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use anyhow::{Result, bail};

use super::cron::Cron;
use super::job::{Id, Job, ScheduleEntry, Spec, State, TaskState};
use super::output::OutputDir;
use super::scheduler;
use super::wake::WakeSink;
use crate::platform::time;
use crate::server::agent::tools::contract::job as port;
use crate::server::storage::ReadPool;
use crate::server::storage::query::{Cond, Query, Sheet};

// The scheduler's own numbers, read from config by whoever builds the factory.
#[derive(Clone)]
pub(crate) struct Values {
    pub(crate) max_concurrent: usize,
    pub(crate) timeout_secs: u64,
    pub(crate) max_output_bytes: usize,
    pub(crate) max_retained: usize,
    // The pool a session job's round trips are counted through.
    pub(crate) reader: ReadPool,
}

// Builds one service per session and owns the shared wake handle.
pub(crate) struct Factory {
    values: Values,
    wake: Arc<dyn WakeSink>,
}

impl Factory {
    pub(crate) fn new(values: Values, wake: Arc<dyn WakeSink>) -> Self {
        OutputDir::clean_root();
        Self { values, wake }
    }

    pub(crate) fn make(&self, session: i64) -> Arc<JobService> {
        let dir = OutputDir::new(
            session,
            self.values.max_output_bytes,
            self.values.max_retained,
        );
        Arc::new(JobService {
            session,
            values: self.values.clone(),
            wake: self.wake.clone(),
            state: Arc::new(Mutex::new(State::default())),
            stop: Arc::new(AtomicBool::new(false)),
            bell: Arc::new((Mutex::new(false), Condvar::new())),
            dir,
        })
    }
}

// The handle one session's tools hold.
pub(crate) struct JobService {
    session: i64,
    values: Values,
    wake: Arc<dyn WakeSink>,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    bell: scheduler::Bell,
    dir: OutputDir,
}

impl JobService {
    // Start the thread the first time something needs a clock; it ends itself once nothing does.
    fn ensure(&self) -> Result<()> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.alive {
            return Ok(());
        }
        st.alive = true;
        if let Err(e) = scheduler::spawn(
            self.session,
            self.values.clone(),
            self.wake.clone(),
            self.state.clone(),
            self.stop.clone(),
            self.bell.clone(),
            self.dir.clone(),
        ) {
            st.alive = false;
            return Err(anyhow::Error::new(e).context("cannot start the job scheduler"));
        }
        Ok(())
    }

    fn cancel_all(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut cancels = Vec::new();
        for task in st.tasks.values_mut() {
            task.cancel.set();
            cancels.push(task.cancel.clone());
            task.wake_on_done = false;
            task.state = TaskState::Canceled;
            if let Some(output) = task.output.take() {
                output.discard();
            }
        }
        st.tasks.clear();
        st.schedules.clear();
        st.running = 0;
        st.pending_wakes.clear();
        drop(st);
        // The stop actions run on threads of their own; the directory must outlive them.
        for cancel in &cancels {
            cancel.settle();
        }
        self.dir.cleanup();
        scheduler::ring(&self.bell);
    }
}

impl Drop for JobService {
    fn drop(&mut self) {
        self.cancel_all();
        self.stop.store(true, Ordering::Relaxed);
        scheduler::ring(&self.bell);
    }
}

impl port::JobHost for JobService {
    fn start(&self, spec: port::JobSpec) -> Result<port::Receipt> {
        let (spec, schedule) = Spec::take(spec);
        let spec = self.fill(spec);
        let now = time::unix_now();
        match schedule {
            port::Schedule::Now => self.now(spec, now),
            port::Schedule::After(delay) => self.after(spec, delay, now),
            port::Schedule::Every { expr, count } => {
                let cron = Cron::parse(&expr)?;
                self.every(spec, cron, count, now)
            }
        }
    }

    fn list(&self) -> Vec<port::Row> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut rows = Vec::new();
        for task in st.tasks.values() {
            rows.push(port::Row {
                id: task.id.to_string(),
                kind: task.kind.clone(),
                state: task.state.to_string(),
                bytes: task.bytes,
                label: task.label.clone(),
            });
        }
        for schedule in st.schedules.values() {
            rows.push(port::Row {
                id: Id::Schedule(schedule.id).to_string(),
                kind: schedule.spec.kind.to_string(),
                state: "scheduled".to_string(),
                bytes: 0,
                label: schedule.spec.label.clone(),
            });
        }
        rows
    }

    fn status(&self, id: &str) -> Result<port::Status> {
        let id = parse_id(id)?;
        // The schedule's figures are read while the table is locked; the round count is not, because it wants a read connection and the pool may have none free.
        let (mut status, target) = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let mut base = port::Status {
                id: id.to_string(),
                state: "scheduled".to_string(),
                exit: None,
                duration: 0,
                bytes: 0,
                truncated: false,
                next: None,
                remaining: None,
                skipped: 0,
                label: None,
                rounds: 0,
            };
            if let Id::Schedule(sid) = id {
                let schedule = st
                    .schedules
                    .get(&sid)
                    .ok_or_else(|| anyhow::anyhow!("no job schedule {id}"))?;
                base.next = schedule.next;
                base.remaining = schedule.remaining;
                base.skipped = schedule.skipped;
                base.label = schedule.spec.label.clone();
                (base, schedule.spec.target)
            } else {
                let task = st
                    .tasks
                    .get(&id)
                    .ok_or_else(|| anyhow::anyhow!("no job {id}"))?;
                base.state = task.state.to_string();
                base.exit = task.exit;
                base.duration = task.duration();
                base.bytes = task.bytes;
                base.truncated = task.truncated;
                base.label = task.label.clone();
                (base, task.target)
            }
        };
        status.rounds = rounds_of(&self.values.reader, target);
        Ok(status)
    }

    fn result(&self, id: &str) -> Result<String> {
        let id = parse_id(id)?;
        if matches!(id, Id::Schedule(_)) {
            bail!("{id} is a schedule; ask for one of its runs");
        }
        let (text, output) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let task = st
                .tasks
                .get_mut(&id)
                .ok_or_else(|| anyhow::anyhow!("no job {id}"))?;
            if task.state.is_active() {
                bail!("{id} is still running");
            }
            if task.state == TaskState::Expired {
                bail!("{id} expired");
            }
            if task.consumed {
                bail!("{id} was already consumed");
            }
            (task.text.take(), task.output.take())
        };
        let text = match output {
            Some(output) => output.read_and_remove()?,
            None => text.unwrap_or_default(),
        };
        if let Some(task) = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .tasks
            .get_mut(&id)
        {
            task.consumed = true;
        }
        self.dir.remove_task_dir(id);
        Ok(text)
    }

    fn cancel(&self, id: &str) -> Result<String> {
        let id = parse_id(id)?;
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match id {
            Id::Schedule(sid) => {
                anyhow::ensure!(st.schedules.remove(&sid).is_some(), "no job schedule {id}");
            }
            Id::Task(_) | Id::Run(_, _) => {
                let task = st
                    .tasks
                    .get_mut(&id)
                    .ok_or_else(|| anyhow::anyhow!("no job {id}"))?;
                if task.state.is_terminal() {
                    bail!("{id} is already {}", task.state);
                }
                task.cancel.set();
                task.wake_on_done = false;
                task.state = TaskState::Canceled;
                task.ended = Some(time::unix_now());
            }
        }
        drop(st);
        scheduler::ring(&self.bell);
        Ok(format!("{id} canceled"))
    }
}

impl JobService {
    fn now(&self, spec: Spec, now: i64) -> Result<port::Receipt> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if spec.needs_slot {
            anyhow::ensure!(
                st.running < self.values.max_concurrent,
                "the job pool is full"
            );
        }
        let id = st.task_id();
        let output = self.dir.maybe_create(id, spec.output)?;
        st.tasks.insert(id, Job::new(id, spec, output, None));
        st.activate(id, now);
        drop(st);
        if let Err(e) = self.ensure() {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(task) = st.tasks.remove(&id)
                && task.needs_slot
            {
                st.running = st.running.saturating_sub(1);
            }
            drop(st);
            self.dir.remove_task_dir(id);
            return Err(e);
        }
        scheduler::run_job(self.state.clone(), self.bell.clone(), id)?;
        Ok(port::Receipt {
            id: id.to_string(),
            text: format!("{id} created"),
            at: None,
        })
    }

    fn after(&self, spec: Spec, delay: std::time::Duration, now: i64) -> Result<port::Receipt> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = st.task_id();
        let output = self.dir.maybe_create(id, spec.output)?;
        let at = now.saturating_add(delay.as_secs() as i64);
        st.tasks.insert(id, Job::new(id, spec, output, Some(at)));
        drop(st);
        self.schedule_receipt(id, at)
    }

    fn every(&self, spec: Spec, cron: Cron, count: Option<u32>, now: i64) -> Result<port::Receipt> {
        anyhow::ensure!(count != Some(0), "`count` must be positive or -1");
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let sid = st.schedule_id();
        let next = cron
            .next(now)
            .ok_or_else(|| anyhow::anyhow!("cron has no next trigger"))?;
        st.schedules.insert(
            sid,
            ScheduleEntry {
                id: sid,
                cron,
                spec,
                remaining: count,
                next: Some(next),
                skipped: 0,
                running: None,
                runs: std::collections::VecDeque::new(),
                next_run: 0,
            },
        );
        drop(st);
        self.schedule_receipt(Id::Schedule(sid), next)
    }

    fn schedule_receipt(&self, id: Id, at: i64) -> Result<port::Receipt> {
        self.ensure()?;
        scheduler::ring(&self.bell);
        let at = time::stamp_unix(at);
        Ok(port::Receipt {
            id: id.to_string(),
            text: format!("{id} created for {at}"),
            at: Some(at),
        })
    }

    fn fill(&self, mut spec: Spec) -> Spec {
        if spec.timeout.is_none() {
            spec.timeout = Some(std::time::Duration::from_secs(self.values.timeout_secs));
        }
        spec
    }
}

// How many HTTP round trips a session has spent: one per block carrying a usage stamp.
fn rounds_of(reader: &ReadPool, session: Option<i64>) -> i64 {
    let Some(session) = session else {
        return 0;
    };
    let Ok(reader) = reader.reader() else {
        return 0;
    };
    let count = || -> anyhow::Result<i64> {
        let ranges = reader.ranges(session)?;
        if ranges.is_empty() {
            return Ok(0);
        }
        let rows = reader.query(
            &Query::new(Sheet::Blocks)
                .columns(&["usage_prompt"])
                .filter(vec![Cond::Within("id", ranges)]),
        )?;
        Ok(rows
            .iter()
            .filter(|row| row["usage_prompt"].is_i64())
            .count() as i64)
    };
    count().unwrap_or(0)
}

// One id as the model wrote it.
fn parse_id(text: &str) -> Result<Id> {
    Id::parse(text).ok_or_else(|| anyhow::anyhow!("`id` must look like `k1`, `s1`, or `s1.1`"))
}
