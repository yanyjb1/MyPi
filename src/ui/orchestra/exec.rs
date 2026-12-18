// Concurrent execution helpers: session init, fail-rewind retries, probes, and human input.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::thread::ScopedJoinHandle;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::ipc::endpoint::Endpoint;

use super::checkpoint::ProbeKey;
use super::log::{BranchLog, EventRecord, ProbeRecord};
use super::run::BranchCtx;
use super::runtime::driver::{self, TurnFailure};
use super::runtime::pool::Pool;
use super::spec::{BranchSpec, ProbeSpec, ProbeWhen, RoleSpec};

#[derive(Debug, Clone)]
pub(crate) struct ExhaustedRole {
    pub role: String,
    pub attempts: Vec<String>,
}

pub(crate) struct WakeBatch {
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

pub(crate) fn infer_wake(
    ctx: &BranchCtx<'_>,
    round: usize,
    sessions: &BTreeMap<String, i64>,
    turns: &BTreeMap<String, String>,
) -> Result<WakeBatch> {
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
                let label_prefix = format!("{}/{branch_id}/{role} [FAIL r{round}", ctx.exp_name);
                scope.spawn(move || {
                    let mut fail_events = Vec::new();
                    let outcome = retry_with_rewind(
                        &ep,
                        &pool,
                        round,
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

    let mut out = WakeBatch {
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
            Err(attempts) => out.exhausted.push(ExhaustedRole { role, attempts }),
        }
    }

    if out.exhausted.is_empty() {
        for (role, prompt) in human_turns {
            let input = ctx
                .human_input
                .context("human role requires `--web` input channel")?;
            out.replies.insert(role.clone(), input.ask(&role, &prompt)?);
        }
    }

    Ok(out)
}

pub(crate) fn run_probes(
    ctx: &BranchCtx<'_>,
    round: usize,
    when: ProbeWhen,
    sessions: &mut BTreeMap<String, i64>,
    probe_done: &mut BTreeSet<ProbeKey>,
    branch_log: &mut BranchLog,
) -> Result<Vec<ExhaustedRole>> {
    let mut exhausted = Vec::new();
    for (probe_idx, probe) in ctx.branch.spec.probe.iter().enumerate() {
        if probe.when != when || !probe.at.contains(&round) {
            continue;
        }
        let group_exhausted = run_probe_group(
            ctx, round, when, probe_idx, probe, sessions, probe_done, branch_log,
        )?;
        exhausted.extend(group_exhausted);
        if !exhausted.is_empty() {
            break;
        }
    }
    Ok(exhausted)
}

// Run a judge-invoked dynamic probe: ask this round's questions on each target's session, then rewind,
// recording answers to probes.jsonl and returning them keyed by role. `answers`/`probe_done` carry a
// paused probe across a resume so finished questions are not asked twice.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_dynamic_probe(
    ctx: &BranchCtx<'_>,
    round: usize,
    who: &BTreeSet<String>,
    ask: &[String],
    times: usize,
    sessions: &mut BTreeMap<String, i64>,
    answers: &mut BTreeMap<String, Vec<String>>,
    probe_done: &mut BTreeSet<ProbeKey>,
    branch_log: &mut BranchLog,
) -> Result<Vec<ExhaustedRole>> {
    let targets: Vec<(String, i64)> = who
        .iter()
        .filter_map(|name| sessions.get(name).map(|id| (name.clone(), *id)))
        .collect();
    let branch_id = ctx.branch.branch_id.as_str();
    let retries = ctx.branch.spec.retries;
    let times = times.max(1);
    let done_snapshot = probe_done.clone();

    let per_role = std::thread::scope(|scope| {
        let handles = targets
            .into_iter()
            .map(|(name, mut sid)| {
                let ep = ctx.endpoint.clone();
                let pool = ctx.pool.clone();
                let done_ref = &done_snapshot;
                let label_prefix =
                    format!("{}/{branch_id}/{name} [FAIL probe r{round}", ctx.exp_name);
                scope.spawn(move || {
                    let mut records: Vec<(ProbeKey, ProbeRecord)> = Vec::new();
                    let mut fail_events = Vec::new();
                    for (question_idx, question) in ask.iter().enumerate() {
                        for attempt_idx in 0..times {
                            let attempt = attempt_idx + 1;
                            let key = ProbeKey {
                                probe_idx: usize::MAX,
                                who: name.clone(),
                                question_idx,
                                attempt,
                            };
                            if done_ref.contains(&key) {
                                continue;
                            }
                            match retry_with_rewind(
                                &ep,
                                &pool,
                                round,
                                &name,
                                &label_prefix,
                                retries,
                                &mut sid,
                                &mut fail_events,
                                |s| driver::probe_turn(ep.clone(), s, question),
                            )? {
                                Ok(res) => {
                                    records.push((
                                        key,
                                        ProbeRecord {
                                            round,
                                            when: ProbeWhen::After,
                                            who: name.clone(),
                                            question: question.clone(),
                                            attempt,
                                            answer: res.answer,
                                            fork_session: res.fork_session,
                                        },
                                    ));
                                    sid = res.next_main_session;
                                }
                                Err(attempts) => {
                                    return Ok((name, sid, records, fail_events, Some(attempts)));
                                }
                            }
                        }
                    }
                    Ok((name, sid, records, fail_events, None))
                })
            })
            .collect();
        join_all(handles, "probe")
    })?;

    let mut exhausted = Vec::new();
    for (name, sid, records, fails, failed_attempts) in per_role {
        sessions.insert(name.clone(), sid);
        branch_log.write_events(&fails)?;
        let slot = answers.entry(name.clone()).or_default();
        for (key, rec) in records {
            branch_log.write_probe(&rec)?;
            slot.push(rec.answer);
            probe_done.insert(key);
        }
        if let Some(attempts) = failed_attempts {
            exhausted.push(ExhaustedRole {
                role: format!("{name} (probe)"),
                attempts,
            });
        }
    }
    Ok(exhausted)
}

#[allow(clippy::too_many_arguments)]
fn run_probe_group(
    ctx: &BranchCtx<'_>,
    round: usize,
    when: ProbeWhen,
    probe_idx: usize,
    probe: &ProbeSpec,
    sessions: &mut BTreeMap<String, i64>,
    probe_done: &mut BTreeSet<ProbeKey>,
    branch_log: &mut BranchLog,
) -> Result<Vec<ExhaustedRole>> {
    let targets: Vec<(String, i64)> = probe
        .who
        .iter()
        .filter_map(|who| sessions.get(who).map(|id| (who.clone(), *id)))
        .collect();
    let branch_id = ctx.branch.branch_id.as_str();
    let retries = ctx.branch.spec.retries;
    let done_snapshot = probe_done.clone();

    let per_role = std::thread::scope(|scope| {
        let handles = targets
            .into_iter()
            .map(|(who, mut sid)| {
                let ep = ctx.endpoint.clone();
                let pool = ctx.pool.clone();
                let questions = probe.ask.clone();
                let times = probe.times;
                let done_ref = &done_snapshot;
                let label_prefix =
                    format!("{}/{branch_id}/{who} [FAIL probe r{round}", ctx.exp_name);
                scope.spawn(move || {
                    let mut records = Vec::new();
                    let mut keys = Vec::new();
                    let mut fail_events = Vec::new();
                    for (question_idx, question) in questions.iter().enumerate() {
                        for attempt_idx in 0..times {
                            let attempt = attempt_idx + 1;
                            let key = ProbeKey {
                                probe_idx,
                                who: who.clone(),
                                question_idx,
                                attempt,
                            };
                            if done_ref.contains(&key) {
                                continue;
                            }
                            match retry_with_rewind(
                                &ep,
                                &pool,
                                round,
                                &who,
                                &label_prefix,
                                retries,
                                &mut sid,
                                &mut fail_events,
                                |s| driver::probe_turn(ep.clone(), s, question),
                            )? {
                                Ok(res) => {
                                    records.push(ProbeRecord {
                                        round,
                                        when,
                                        who: who.clone(),
                                        question: question.clone(),
                                        attempt,
                                        answer: res.answer,
                                        fork_session: res.fork_session,
                                    });
                                    keys.push(key);
                                    sid = res.next_main_session;
                                }
                                Err(attempts) => {
                                    return Ok((
                                        who,
                                        sid,
                                        records,
                                        keys,
                                        fail_events,
                                        Some(attempts),
                                    ));
                                }
                            }
                        }
                    }
                    Ok((who, sid, records, keys, fail_events, None))
                })
            })
            .collect();
        join_all(handles, "probe")
    })?;

    let mut exhausted = Vec::new();
    for (who, sid, records, keys, fails, failed_attempts) in per_role {
        sessions.insert(who.clone(), sid);
        branch_log.write_events(&fails)?;
        for rec in &records {
            branch_log.write_probe(rec)?;
        }
        for key in keys {
            probe_done.insert(key);
        }
        if let Some(attempts) = failed_attempts {
            exhausted.push(ExhaustedRole {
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
    round: usize,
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
                    round,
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
