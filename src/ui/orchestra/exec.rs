// Per-tick concurrent execution: session init, fail-rewind retries, probes, and human stdin.

use std::collections::BTreeMap;
use std::path::Path;
use std::thread::ScopedJoinHandle;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::ipc::endpoint::Endpoint;

use super::log::{BranchLog, EventRecord, ProbeRecord};
use super::run::BranchCtx;
use super::runtime::driver::{self, TurnFailure};
use super::runtime::pool::Pool;
use super::spec::{BranchSpec, ProbeSpec, RoleSpec};

pub(crate) struct ExhaustedRole {
    pub branch_id: String,
    pub tick: usize,
    pub role: String,
    pub attempts: Vec<String>,
}

pub(crate) struct TickBatch {
    pub sessions: BTreeMap<String, i64>,
    pub replies: BTreeMap<String, String>,
    pub fail_events: Vec<EventRecord>,
    pub exhausted: Vec<ExhaustedRole>,
}

pub(crate) fn join_all<T>(
    handles: Vec<ScopedJoinHandle<'_, Result<T>>>,
    label: &str,
) -> Result<Vec<T>> {
    handles
        .into_iter()
        .map(|h| match h.join() {
            Ok(res) => res,
            Err(_) => bail!("{label} thread panicked"),
        })
        .collect()
}

pub(crate) fn create_role_sessions(ctx: &BranchCtx<'_>) -> Result<BTreeMap<String, i64>> {
    let cards = load_cards(ctx.base_dir, ctx.branch)?;
    let ai_roles: Vec<(&String, &RoleSpec)> = ctx
        .branch
        .spec
        .roles
        .iter()
        .filter(|(_, r)| !r.human)
        .collect();

    let pairs = std::thread::scope(|scope| {
        let handles = ai_roles
            .into_iter()
            .map(|(role_name, role)| {
                let ep = ctx.endpoint.clone();
                let pool = ctx.pool.clone();
                let cwd = ctx.cwd;
                let session_name = format!("{}/{}/{role_name}", ctx.exp_name, ctx.branch.branch_id);
                let card = cards.get(role_name).map(String::as_str).unwrap_or("");
                scope.spawn(move || {
                    let _permit = pool.acquire();
                    let id = driver::create_session(ep, cwd, &session_name, role_name, role, card)?;
                    Ok((role_name.clone(), id))
                })
            })
            .collect();
        join_all(handles, "session init")
    })?;

    Ok(pairs.into_iter().collect())
}

pub(crate) fn infer_tick(
    ctx: &BranchCtx<'_>,
    tick: usize,
    sessions: &BTreeMap<String, i64>,
    turns: &BTreeMap<String, String>,
) -> Result<TickBatch> {
    let mut ai_turns = Vec::new();
    let mut human_turns = Vec::new();
    for (role, prompt) in turns {
        if let Some(&sid) = sessions.get(role) {
            ai_turns.push((role.clone(), sid, prompt.clone()));
        } else {
            human_turns.push((role.clone(), prompt.clone()));
        }
    }

    let branch_id = ctx.branch.branch_id.as_str();
    let retries = ctx.branch.spec.retries;
    let ai_outcomes = std::thread::scope(|scope| {
        let handles = ai_turns
            .into_iter()
            .map(|(role, mut sid, prompt)| {
                let ep = ctx.endpoint.clone();
                let pool = ctx.pool.clone();
                let label_prefix = format!("{}/{branch_id}/{role} [FAIL t{tick}", ctx.exp_name);
                scope.spawn(move || {
                    let mut fail_events = Vec::new();
                    let outcome = retry_with_rewind(
                        &ep,
                        &pool,
                        tick,
                        &role,
                        &label_prefix,
                        retries,
                        &mut sid,
                        &mut fail_events,
                        |s| driver::run_turn(ep.clone(), s, &prompt).map(|r| r.reply),
                    )?;
                    Ok((role, sid, outcome, fail_events))
                })
            })
            .collect();
        join_all(handles, "inference")
    })?;

    let mut out = TickBatch {
        sessions: BTreeMap::new(),
        replies: BTreeMap::new(),
        fail_events: Vec::new(),
        exhausted: Vec::new(),
    };
    for (role, sid, outcome, fails) in ai_outcomes {
        out.sessions.insert(role.clone(), sid);
        out.fail_events.extend(fails);
        match outcome {
            Ok(reply) => {
                out.replies.insert(role, reply);
            }
            Err(attempts) => out.exhausted.push(ExhaustedRole {
                branch_id: branch_id.to_string(),
                tick,
                role,
                attempts,
            }),
        }
    }

    for (role, prompt) in human_turns {
        let input = ctx
            .human_input
            .context("human role requires `--web` input channel")?;
        out.replies.insert(role.clone(), input.ask(&role, &prompt)?);
    }

    Ok(out)
}

pub(crate) fn run_probes(
    ctx: &BranchCtx<'_>,
    tick: usize,
    probe: &ProbeSpec,
    sessions: &mut BTreeMap<String, i64>,
    branch_log: &mut BranchLog,
) -> Result<Vec<ExhaustedRole>> {
    let targets: Vec<(String, i64)> = probe
        .who
        .iter()
        .filter_map(|who| sessions.get(who).map(|id| (who.clone(), *id)))
        .collect();
    let branch_id = ctx.branch.branch_id.as_str();
    let retries = ctx.branch.spec.retries;

    let per_role = std::thread::scope(|scope| {
        let handles = targets
            .into_iter()
            .map(|(who, mut sid)| {
                let ep = ctx.endpoint.clone();
                let pool = ctx.pool.clone();
                let questions = probe.ask.clone();
                let times = probe.times;
                let label_prefix =
                    format!("{}/{branch_id}/{who} [FAIL probe t{tick}", ctx.exp_name);
                scope.spawn(move || {
                    let mut records = Vec::with_capacity(questions.len() * times);
                    let mut fail_events = Vec::new();
                    for question in &questions {
                        for attempt_idx in 0..times {
                            match retry_with_rewind(
                                &ep,
                                &pool,
                                tick,
                                &who,
                                &label_prefix,
                                retries,
                                &mut sid,
                                &mut fail_events,
                                |s| driver::probe_turn(ep.clone(), s, question),
                            )? {
                                Ok(res) => {
                                    records.push(ProbeRecord {
                                        tick,
                                        who: who.clone(),
                                        question: question.clone(),
                                        attempt: attempt_idx + 1,
                                        answer: res.answer,
                                        fork_session: res.fork_session,
                                    });
                                    sid = res.next_main_session;
                                }
                                Err(attempts) => {
                                    return Ok((who, sid, records, fail_events, Some(attempts)));
                                }
                            }
                        }
                    }
                    Ok((who, sid, records, fail_events, None))
                })
            })
            .collect();
        join_all(handles, "probe")
    })?;

    let mut exhausted = Vec::new();
    for (who, sid, records, fails, failed_attempts) in per_role {
        sessions.insert(who.clone(), sid);
        branch_log.write_events(&fails)?;
        for rec in &records {
            branch_log.write_probe(rec)?;
        }
        if let Some(attempts) = failed_attempts {
            exhausted.push(ExhaustedRole {
                branch_id: branch_id.to_string(),
                tick,
                role: format!("{who} (probe)"),
                attempts,
            });
        }
    }
    Ok(exhausted)
}

// Run one IPC operation with up to `retries` fail-rewind-and-tag attempts, preserving prefix cache.
#[allow(clippy::too_many_arguments)]
fn retry_with_rewind<T, F>(
    endpoint: &Endpoint,
    pool: &Pool,
    tick: usize,
    who: &str,
    label_prefix: &str,
    retries: usize,
    session_id: &mut i64,
    fail_events: &mut Vec<EventRecord>,
    mut op: F,
) -> Result<std::result::Result<T, Vec<String>>>
where
    F: FnMut(i64) -> std::result::Result<T, TurnFailure>,
{
    let max_attempts = retries.saturating_add(1);
    let mut errors = Vec::new();

    for attempt in 1..=max_attempts {
        let permit = pool.acquire();
        match op(*session_id) {
            Ok(val) => return Ok(Ok(val)),
            Err(failure) => {
                let failed_session = *session_id;
                let fail_label = format!("{label_prefix}#{attempt}]");
                let next_session = driver::recover_failed_turn(
                    endpoint.clone(),
                    failed_session,
                    &failure,
                    &fail_label,
                )
                .with_context(|| {
                    format!("failed to rewind failed turn for `{who}` on session {failed_session}")
                })?;
                *session_id = next_session;
                fail_events.push(EventRecord::Fail {
                    tick,
                    who: who.to_string(),
                    attempt,
                    failed_session,
                    next_session,
                    error: failure.error.clone(),
                });
                errors.push(failure.error);
            }
        }
        drop(permit);
        if attempt < max_attempts {
            std::thread::sleep(Duration::from_secs((attempt as u64).min(4)));
        }
    }
    Ok(Err(errors))
}

fn load_cards(base_dir: &Path, branch: &BranchSpec) -> Result<BTreeMap<String, String>> {
    let mut cards = BTreeMap::new();
    for (name, role) in &branch.spec.roles {
        let text = match &role.card {
            Some(rel) => {
                let p = Path::new(rel);
                let full = if p.is_absolute() {
                    p.to_path_buf()
                } else {
                    base_dir.join(p)
                };
                std::fs::read_to_string(&full).with_context(|| {
                    format!(
                        "cannot read card `{}` for role `{name}` in branch `{}`",
                        full.display(),
                        branch.branch_id
                    )
                })?
            }
            None => String::new(),
        };
        cards.insert(name.clone(), text);
    }
    Ok(cards)
}
