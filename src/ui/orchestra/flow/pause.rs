// Why a branch stopped short: the pause outcome types and the checkpoint-then-cancel helpers.

use std::sync::atomic::Ordering;

use super::super::checkpoint::{Checkpoint, UndeliveredEvent};
use super::super::exec::ExhaustedRole;
use super::super::log::{BranchLog, EventRecord};
use super::super::run::BranchCtx;
use super::super::runtime::judge::JudgeError;

// Why a branch stopped short of finishing.
pub(crate) enum PauseDetail {
    InferenceExhausted(Vec<ExhaustedRole>),
    JudgeError(String),
}

pub(crate) struct PauseReport {
    pub branch_id: String,
    pub round: usize,
    pub call: String,
    pub detail: PauseDetail,
}

pub(crate) enum BranchOutcome {
    Done,
    Cancelled,
    Paused(PauseReport),
}

pub(crate) fn pause_on_judge_error(
    ctx: &BranchCtx<'_>,
    cp: &mut Checkpoint,
    branch_log: &mut BranchLog,
    call: &str,
    err: JudgeError,
) -> anyhow::Result<BranchOutcome> {
    let reason = err.to_string();
    branch_log.write_event(&EventRecord::Pause {
        round: cp.round,
        reason: reason.clone(),
    })?;
    cp.save(&ctx.branch_dir)?;
    ctx.cancel.store(true, Ordering::Relaxed);
    Ok(BranchOutcome::Paused(PauseReport {
        branch_id: ctx.branch.branch_id.clone(),
        round: cp.round,
        call: call.to_string(),
        detail: PauseDetail::JudgeError(reason),
    }))
}

pub(crate) fn pause_on_inference_exhausted(
    ctx: &BranchCtx<'_>,
    cp: &mut Checkpoint,
    branch_log: &mut BranchLog,
    call: &str,
    exhausted: Vec<ExhaustedRole>,
) -> anyhow::Result<BranchOutcome> {
    let roles: Vec<&str> = exhausted.iter().map(|r| r.role.as_str()).collect();
    let reason = format!("inference retries exhausted for: {}", roles.join(", "));
    branch_log.write_event(&EventRecord::Pause {
        round: cp.round,
        reason,
    })?;
    cp.save(&ctx.branch_dir)?;
    ctx.cancel.store(true, Ordering::Relaxed);
    Ok(BranchOutcome::Paused(PauseReport {
        branch_id: ctx.branch.branch_id.clone(),
        round: cp.round,
        call: call.to_string(),
        detail: PauseDetail::InferenceExhausted(exhausted),
    }))
}

pub(crate) fn undelivered_label(event: &UndeliveredEvent) -> &str {
    match event {
        UndeliveredEvent::Start { .. } => "start",
        UndeliveredEvent::Result { call, .. } => call.as_str(),
    }
}
