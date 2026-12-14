// The shapes one session's scheduler keeps in memory.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use super::cron::Cron;
use super::output::OutputFile;
use crate::server::agent::tools::contract::job::{JobRunner, JobSpec, Schedule};

// A task (`k1`), a schedule (`s1`), or one schedule run (`s1.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Id {
    Task(u64),
    Schedule(u64),
    Run(u64, u32),
}

impl Id {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Some(rest) = text.strip_prefix('k') {
            return Some(Id::Task(rest.parse().ok()?));
        }
        let rest = text.strip_prefix('s')?;
        if let Some((schedule, run)) = rest.split_once('.') {
            return Some(Id::Run(schedule.parse().ok()?, run.parse().ok()?));
        }
        Some(Id::Schedule(rest.parse().ok()?))
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Id::Task(n) => write!(f, "k{n}"),
            Id::Schedule(n) => write!(f, "s{n}"),
            Id::Run(s, n) => write!(f, "s{s}.{n}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TaskState {
    Scheduled,
    Waiting,
    Running,
    Done,
    Failed,
    Canceled,
    Expired,
}

impl TaskState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            TaskState::Scheduled => "scheduled",
            TaskState::Waiting => "waiting",
            TaskState::Running => "running",
            TaskState::Done => "done",
            TaskState::Failed => "failed",
            TaskState::Canceled => "canceled",
            TaskState::Expired => "expired",
        }
    }

    pub(crate) fn is_terminal(self) -> bool {
        matches!(
            self,
            TaskState::Done | TaskState::Failed | TaskState::Canceled | TaskState::Expired
        )
    }

    pub(crate) fn is_active(self) -> bool {
        !self.is_terminal()
    }
}

impl std::fmt::Display for TaskState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

// A run's conditions, with its schedule taken apart.
#[derive(Clone)]
pub(crate) struct Spec {
    pub(crate) runner: Arc<dyn JobRunner>,
    pub(crate) timeout: Option<Duration>,
    pub(crate) output: bool,
    pub(crate) needs_slot: bool,
    pub(crate) kind: &'static str,
    pub(crate) wake_on_done: bool,
    pub(crate) target: Option<i64>,
    pub(crate) label: Option<String>,
}

impl Spec {
    // Split one submitted task into what a run needs and when it is due.
    pub(crate) fn take(spec: JobSpec) -> (Self, Schedule) {
        let taken = Self {
            runner: spec.runner,
            timeout: spec.timeout,
            output: spec.output,
            needs_slot: spec.needs_slot,
            kind: spec.kind,
            wake_on_done: spec.wake_on_done,
            target: spec.target,
            label: spec.label,
        };
        (taken, spec.schedule)
    }
}

pub(crate) struct Job {
    pub(crate) id: Id,
    pub(crate) runner: Option<Arc<dyn JobRunner>>,
    pub(crate) kind: String,
    pub(crate) timeout: Duration,
    pub(crate) output: Option<OutputFile>,
    pub(crate) state: TaskState,
    pub(crate) started: Option<i64>,
    pub(crate) ended: Option<i64>,
    pub(crate) exit: Option<i32>,
    pub(crate) bytes: usize,
    pub(crate) truncated: bool,
    pub(crate) cancel: Arc<crate::platform::stop::Stop>,
    pub(crate) consumed: bool,
    pub(crate) start_at: Option<i64>,
    pub(crate) schedule: Option<u64>,
    pub(crate) wake_on_done: bool,
    pub(crate) needs_slot: bool,
    pub(crate) text: Option<String>,
    pub(crate) target: Option<i64>,
    pub(crate) label: Option<String>,
}

impl Job {
    pub(crate) fn new(
        id: Id,
        spec: Spec,
        output: Option<OutputFile>,
        start_at: Option<i64>,
    ) -> Self {
        Self {
            id,
            runner: Some(spec.runner),
            kind: spec.kind.to_string(),
            timeout: spec.timeout.unwrap_or_default(),
            output,
            state: TaskState::Scheduled,
            started: None,
            ended: None,
            exit: None,
            bytes: 0,
            truncated: false,
            cancel: crate::platform::stop::Stop::new(),
            consumed: false,
            start_at,
            schedule: None,
            wake_on_done: spec.wake_on_done,
            needs_slot: spec.needs_slot,
            text: None,
            target: spec.target,
            label: spec.label,
        }
    }

    pub(crate) fn duration(&self) -> u64 {
        match (self.started, self.ended) {
            (Some(start), Some(end)) => end.saturating_sub(start).max(0) as u64,
            _ => 0,
        }
    }
}

pub(crate) struct ScheduleEntry {
    pub(crate) id: u64,
    pub(crate) cron: Cron,
    pub(crate) spec: Spec,
    pub(crate) remaining: Option<u32>,
    pub(crate) next: Option<i64>,
    pub(crate) skipped: u32,
    pub(crate) running: Option<Id>,
    pub(crate) runs: VecDeque<Id>,
    pub(crate) next_run: u32,
}

#[derive(Default)]
pub(crate) struct State {
    pub(crate) tasks: BTreeMap<Id, Job>,
    pub(crate) schedules: BTreeMap<u64, ScheduleEntry>,
    pub(crate) running: usize,
    pub(crate) next_task: u64,
    pub(crate) next_schedule: u64,
    pub(crate) pending_wakes: Vec<String>,
    // Whether a scheduler thread exists; read and written under this state's own lock.
    pub(crate) alive: bool,
}

impl State {
    pub(crate) fn task_id(&mut self) -> Id {
        self.next_task += 1;
        Id::Task(self.next_task)
    }

    pub(crate) fn schedule_id(&mut self) -> u64 {
        self.next_schedule += 1;
        self.next_schedule
    }

    pub(crate) fn activate(&mut self, id: Id, now: i64) {
        let Some(task) = self.tasks.get_mut(&id) else {
            return;
        };
        task.state = TaskState::Running;
        task.started = Some(now);
        if task.needs_slot {
            self.running += 1;
        }
    }

    pub(crate) fn finish(
        &mut self,
        id: Id,
        state: TaskState,
        now: i64,
        exit: Option<i32>,
        text: Option<String>,
        output: Option<OutputFile>,
        wake: Option<String>,
        fallback_needs_slot: bool,
    ) {
        let Some(task) = self.tasks.get_mut(&id) else {
            if fallback_needs_slot {
                self.running = self.running.saturating_sub(1);
            }
            return;
        };
        task.ended = Some(now);
        if let Some(output) = output {
            task.bytes = output.bytes();
            task.truncated = output.truncated();
            task.output = Some(output);
        }
        task.exit = exit;
        if let Some(text) = text {
            task.text = Some(text);
        }
        task.state = state;
        let needs_slot = task.needs_slot;
        let schedule = task.schedule;
        let notice = task
            .wake_on_done
            .then(|| wake.unwrap_or_else(|| super::wake::job_status(task)));
        if needs_slot {
            self.running = self.running.saturating_sub(1);
        }
        if let Some(sid) = schedule
            && let Some(entry) = self.schedules.get_mut(&sid)
            && entry.running == Some(id)
        {
            entry.running = None;
        }
        if let Some(text) = notice {
            self.pending_wakes.push(text);
        }
    }
}
