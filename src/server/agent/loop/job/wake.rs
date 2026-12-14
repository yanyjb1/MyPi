// Wake messages and the sink the API implements.

use super::job::{Id, Job, TaskState};

#[derive(Debug, Clone)]
pub struct Wake {
    pub(crate) session: i64,
    pub(crate) text: String,
}

pub trait WakeSink: Send + Sync {
    fn wake(&self, wake: Wake);
}

pub(crate) fn job_status(task: &Job) -> String {
    let word = match task.state {
        TaskState::Done => "finished",
        TaskState::Failed => "failed",
        TaskState::Canceled => "canceled",
        TaskState::Expired => "expired",
        TaskState::Running | TaskState::Waiting | TaskState::Scheduled => "ended",
    };
    let mut text = format!("{} {word}", task.id);
    if let Some(code) = task.exit {
        text.push_str(&format!(", exit {code}"));
    }
    text.push_str(&format!(", {}s, {} bytes", task.duration(), task.bytes));
    if task.truncated {
        text.push_str(", truncated");
    }
    text
}

pub(crate) fn skipped(id: Id, reason: &str, skipped: u32) -> String {
    format!("{id} skipped ({reason}), {skipped} times so far")
}
