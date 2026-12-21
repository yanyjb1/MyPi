// Advance one validated judge call to the result event it answers the judge with.

use std::collections::BTreeMap;

use serde_json::json;

use super::super::checkpoint::{Checkpoint, PendingCall, UndeliveredEvent};
use super::super::exec;
use super::super::log::{BranchLog, EventRecord};
use super::super::run::BranchCtx;
use super::super::runtime::judge::Judge;
use super::super::spec::ProbeWhen;
use super::pause::{BranchOutcome, pause_on_inference_exhausted};

// The `start` params: the branch matrix values plus this branch's seed, so the judge reads one object.
fn start_params(ctx: &BranchCtx<'_>) -> BTreeMap<String, serde_json::Value> {
    let mut params = ctx.branch.params.clone();
    params.insert("seed".to_string(), serde_json::json!(ctx.branch.seed));
    params
}

// What one advanced call tells the branch loop to do next.
pub(crate) enum StepControl {
    Continue,
    Finish(BranchOutcome),
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_pending_call(
    ctx: &BranchCtx<'_>,
    role_names: &[String],
    pending: PendingCall,
    cp: &mut Checkpoint,
    branch_log: &mut BranchLog,
    judge: &mut Judge,
) -> anyhow::Result<StepControl> {
    match pending {
        PendingCall::InitBeforeProbes { mut probe_done } => {
            let exhausted = exec::run_probes(
                ctx,
                0,
                ProbeWhen::Before,
                &mut cp.sessions,
                &mut probe_done,
                branch_log,
            )?;
            if !exhausted.is_empty() {
                cp.pending_call = Some(PendingCall::InitBeforeProbes { probe_done });
                return Ok(StepControl::Finish(pause_on_inference_exhausted(
                    ctx,
                    cp,
                    branch_log,
                    "init_before_probes",
                    exhausted,
                )?));
            }
            cp.undelivered_event = Some(UndeliveredEvent::Start {
                round: 0,
                roles: role_names.to_vec(),
                params: start_params(ctx),
            });
            cp.save(&ctx.branch_dir)?;
            Ok(StepControl::Continue)
        }
        PendingCall::Wake { turns, mut replies } => {
            let remaining: BTreeMap<String, String> = turns
                .iter()
                .filter(|(role, _)| !replies.contains_key(*role))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();

            if !remaining.is_empty() {
                let batch = exec::infer_wake(ctx, cp.round, &cp.sessions, &remaining)?;
                cp.sessions.extend(batch.sessions);
                branch_log.write_events(&batch.fail_events)?;
                for (role, text) in batch.replies {
                    branch_log.write_event(&EventRecord::Reply {
                        round: cp.round,
                        from: role.clone(),
                        text: text.clone(),
                    })?;
                    replies.insert(role, text);
                }
                if !batch.exhausted.is_empty() {
                    cp.pending_call = Some(PendingCall::Wake { turns, replies });
                    return Ok(StepControl::Finish(pause_on_inference_exhausted(
                        ctx,
                        cp,
                        branch_log,
                        "wake",
                        batch.exhausted,
                    )?));
                }
            }

            cp.undelivered_event = Some(UndeliveredEvent::Result {
                call: "wake".to_string(),
                round: cp.round,
                result: json!({ "replies": replies }),
            });
            cp.save(&ctx.branch_dir)?;
            Ok(StepControl::Continue)
        }
        PendingCall::Probe {
            who,
            ask,
            times,
            mut answers,
            mut probe_done,
        } => {
            let exhausted = exec::run_dynamic_probe(
                ctx,
                cp.round,
                &who,
                &ask,
                times,
                &mut cp.sessions,
                &mut answers,
                &mut probe_done,
                branch_log,
            )?;
            if !exhausted.is_empty() {
                cp.pending_call = Some(PendingCall::Probe {
                    who,
                    ask,
                    times,
                    answers,
                    probe_done,
                });
                return Ok(StepControl::Finish(pause_on_inference_exhausted(
                    ctx, cp, branch_log, "probe", exhausted,
                )?));
            }
            cp.pending_call = None;
            cp.undelivered_event = Some(UndeliveredEvent::Result {
                call: "probe".to_string(),
                round: cp.round,
                result: json!({ "answers": answers }),
            });
            cp.save(&ctx.branch_dir)?;
            Ok(StepControl::Continue)
        }
        PendingCall::NextRound {
            mut advanced,
            mut probe_done,
        } => {
            if !advanced {
                let exhausted = exec::run_probes(
                    ctx,
                    cp.round,
                    ProbeWhen::After,
                    &mut cp.sessions,
                    &mut probe_done,
                    branch_log,
                )?;
                if !exhausted.is_empty() {
                    cp.pending_call = Some(PendingCall::NextRound {
                        advanced: false,
                        probe_done,
                    });
                    return Ok(StepControl::Finish(pause_on_inference_exhausted(
                        ctx,
                        cp,
                        branch_log,
                        "next_round",
                        exhausted,
                    )?));
                }

                cp.round += 1;
                advanced = true;
                probe_done.clear();

                if cp.round >= ctx.branch.spec.max_rounds {
                    judge.send_end_and_close("max_rounds");
                    let outcome =
                        finish_branch(cp.round, "max_rounds", &ctx.branch_dir, cp, branch_log)?;
                    return Ok(StepControl::Finish(outcome));
                }

                branch_log.write_event(&EventRecord::Round { round: cp.round })?;
                cp.pending_call = Some(PendingCall::NextRound {
                    advanced,
                    probe_done: probe_done.clone(),
                });
                cp.save(&ctx.branch_dir)?;
            }

            let exhausted = exec::run_probes(
                ctx,
                cp.round,
                ProbeWhen::Before,
                &mut cp.sessions,
                &mut probe_done,
                branch_log,
            )?;
            if !exhausted.is_empty() {
                cp.pending_call = Some(PendingCall::NextRound {
                    advanced: true,
                    probe_done,
                });
                return Ok(StepControl::Finish(pause_on_inference_exhausted(
                    ctx,
                    cp,
                    branch_log,
                    "next_round",
                    exhausted,
                )?));
            }

            cp.pending_call = None;
            cp.undelivered_event = Some(UndeliveredEvent::Result {
                call: "next_round".to_string(),
                round: cp.round,
                result: json!({ "round": cp.round }),
            });
            cp.save(&ctx.branch_dir)?;
            Ok(StepControl::Continue)
        }
        PendingCall::Stop { mut probe_done } => {
            let exhausted = exec::run_probes(
                ctx,
                cp.round,
                ProbeWhen::After,
                &mut cp.sessions,
                &mut probe_done,
                branch_log,
            )?;
            if !exhausted.is_empty() {
                cp.pending_call = Some(PendingCall::Stop { probe_done });
                return Ok(StepControl::Finish(pause_on_inference_exhausted(
                    ctx, cp, branch_log, "stop", exhausted,
                )?));
            }
            judge.send_end_and_close("stop");
            let outcome = finish_branch(cp.round, "stop", &ctx.branch_dir, cp, branch_log)?;
            Ok(StepControl::Finish(outcome))
        }
    }
}

fn finish_branch(
    round: usize,
    reason: &str,
    branch_dir: &std::path::Path,
    cp: &mut Checkpoint,
    log: &mut BranchLog,
) -> anyhow::Result<BranchOutcome> {
    cp.done = true;
    cp.pending_call = None;
    cp.undelivered_event = None;
    log.write_event(&EventRecord::Done {
        round,
        reason: reason.to_string(),
    })?;
    cp.save(branch_dir)?;
    Ok(BranchOutcome::Done)
}
