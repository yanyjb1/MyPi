// Advance one validated judge call to the result event it answers the judge with.

use std::collections::BTreeMap;

use serde_json::json;

use super::super::checkpoint::{Checkpoint, PendingCall, UndeliveredEvent};
use super::super::exec;
use super::super::log::{BranchLog, EventRecord};
use super::super::run::BranchCtx;
use super::super::runtime::judge::{Judge, RoleInfo};
use super::super::spec::ProbeWhen;
use super::pause::{BranchOutcome, pause_on_inference_exhausted};

// The `start` params: branch matrix values plus seed and max_rounds, so the judge reads one object.
fn start_params(ctx: &BranchCtx<'_>) -> BTreeMap<String, serde_json::Value> {
    let mut params = ctx.branch.params.clone();
    params
        .entry("seed".to_string())
        .or_insert_with(|| serde_json::json!(ctx.branch.seed));
    params
        .entry("max_rounds".to_string())
        .or_insert_with(|| serde_json::json!(ctx.branch.spec.max_rounds));
    params
}

fn start_roles(ctx: &BranchCtx<'_>, role_names: &[String]) -> Vec<RoleInfo> {
    role_names
        .iter()
        .map(|name| {
            let spec = &ctx.branch.spec.roles[name];
            RoleInfo {
                name: name.clone(),
                group: spec.group.clone(),
                label: spec.label.clone(),
                vars: spec.vars.clone(),
            }
        })
        .collect()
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
    last: &mut BTreeMap<String, exec::LastWake>,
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
                roles: start_roles(ctx, role_names),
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
                let batch = exec::infer_wake(ctx, cp.round, &cp.sessions, &remaining, branch_log)?;
                cp.sessions.extend(batch.sessions);
                replies.extend(batch.replies);
                last.extend(batch.last);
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
                result: json!({
                    "file": ctx.branch_dir.join("events.jsonl"),
                    "replies": replies,
                }),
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
                result: json!({
                    "file": ctx.branch_dir.join("probes.jsonl"),
                    "answers": answers,
                }),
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
        PendingCall::Retry {
            role,
            session,
            prompt,
            mut replies,
            rewound,
        } => {
            let rewind_pending = !rewound;
            let (result, final_sid) = exec::retry(
                ctx,
                cp.round,
                &role,
                session,
                &prompt,
                rewind_pending,
                branch_log,
            )?;
            match result {
                Ok(res) => {
                    let record = branch_log.write_event(&EventRecord::Reply {
                        round: cp.round,
                        from: role.clone(),
                        text: res.reply,
                    })?;
                    cp.sessions.insert(role.clone(), final_sid);
                    replies.insert(role.clone(), record);
                    branch_log.write_event(&EventRecord::Unparsed {
                        round: cp.round,
                        who: role.clone(),
                    })?;
                    cp.pending_call = None;
                    cp.undelivered_event = Some(UndeliveredEvent::Result {
                        call: "retry".to_string(),
                        round: cp.round,
                        result: json!({
                            "file": ctx.branch_dir.join("events.jsonl"),
                            "replies": replies,
                        }),
                    });
                    cp.save(&ctx.branch_dir)?;
                    Ok(StepControl::Continue)
                }
                Err(attempts) => {
                    cp.pending_call = Some(PendingCall::Retry {
                        role: role.clone(),
                        session: final_sid,
                        prompt,
                        replies,
                        rewound: true,
                    });
                    Ok(StepControl::Finish(pause_on_inference_exhausted(
                        ctx,
                        cp,
                        branch_log,
                        "retry",
                        vec![exec::ExhaustedRole { role, attempts }],
                    )?))
                }
            }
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
