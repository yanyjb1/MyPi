// Concurrent execution helpers: session init, fail-rewind retries, probes, and human input.

use std::collections::{BTreeMap, BTreeSet};
use std::thread::ScopedJoinHandle;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use super::checkpoint::ProbeKey;
use super::log::{BranchLog, EventRecord, ProbeRecord, RecordRef};
use super::run::BranchCtx;
use super::runtime::driver::{self, TurnFailure, WorkerConn};
use super::spec::{ProbeSpec, ProbeWhen};

#[derive(Debug, Clone)]
pub(crate) struct ExhaustedRole {
    pub role: String,
    pub attempts: Vec<String>,
}

// One role's last wake prompt, replayed verbatim on a judge re-ask; the rewind anchor is read live, never cached.
#[derive(Debug, Clone)]
pub(crate) struct LastWake {
    pub prompt: String,
}

pub(crate) struct WakeBatch {
    pub sessions: BTreeMap<String, i64>,
    pub replies: BTreeMap<String, RecordRef>,
    pub last: BTreeMap<String, LastWake>,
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
    let jobs: Vec<_> = ctx
        .branch
        .spec
        .roles
        .iter()
        .filter(|(_, r)| !r.human)
        .map(|(role_name, role)| {
            let cwd = ctx.cwd.to_path_buf();
            let role_name = role_name.clone();
            let role = role.clone();
            let session_name = format!("{}/{}/{role_name}", ctx.exp_name, ctx.branch.branch_id);
            move |conn: &mut WorkerConn| {
                let id = driver::create_session(conn, &cwd, &session_name, &role_name, &role)?;
                Ok((role_name, id))
            }
        })
        .collect();

    let pairs = ctx.pool.execute_batch(jobs, "session init")?;
    Ok(pairs.into_iter().collect())
}

pub(crate) fn infer_wake(
    ctx: &BranchCtx<'_>,
    round: usize,
    sessions: &BTreeMap<String, i64>,
    turns: &BTreeMap<String, String>,
    branch_log: &mut BranchLog,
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

    let branch_id = ctx.branch.branch_id.clone();
    let exp_name = ctx.exp_name.to_string();
    let retries = ctx.branch.spec.retries;
    let jobs: Vec<_> = ai_turns
        .into_iter()
        .map(|(role, mut sid, prompt)| {
            let label_prefix = format!("{exp_name}/{branch_id}/{role} [FAIL r{round}");
            move |conn: &mut WorkerConn| {
                let mut fail_events = Vec::new();
                let outcome = retry_with_rewind(
                    conn,
                    round,
                    &role,
                    &label_prefix,
                    retries,
                    &mut sid,
                    &mut fail_events,
                    |c, s| driver::run_turn(c, s, &prompt),
                )?;
                Ok((role, sid, prompt, outcome, fail_events))
            }
        })
        .collect();

    let mut out = WakeBatch {
        sessions: BTreeMap::new(),
        replies: BTreeMap::new(),
        last: BTreeMap::new(),
        exhausted: Vec::new(),
    };
    ctx.pool
        .execute_stream(jobs, "inference", |(role, sid, prompt, outcome, fails)| {
            out.sessions.insert(role.clone(), sid);
            branch_log.write_events(&fails)?;
            match outcome {
                Ok(res) => {
                    let reply = res.reply;
                    let record_ref = branch_log.write_event(&EventRecord::Reply {
                        round,
                        from: role.clone(),
                        text: reply,
                    })?;
                    out.last.insert(role.clone(), LastWake { prompt });
                    out.replies.insert(role, record_ref);
                }
                Err(attempts) => out.exhausted.push(ExhaustedRole { role, attempts }),
            }
            Ok(())
        })?;

    if out.exhausted.is_empty() {
        for (role, prompt) in human_turns {
            let input = ctx
                .human_input
                .context("human role requires `--web` input channel")?;
            let text = input.ask(&role, &prompt)?;
            let record_ref = branch_log.write_event(&EventRecord::Reply {
                round,
                from: role.clone(),
                text,
            })?;
            out.replies.insert(role, record_ref);
        }
    }

    Ok(out)
}

// Re-ask one role's last wake verbatim. The first attempt still sits on the old reply, so `rewind_pending` rewinds that turn onto a preserved fork before re-asking; a retry re-entered after a pause is already rewound and skips it. Either way the identical prompt runs through the fail-rewind cycle.
pub(crate) fn retry(
    ctx: &BranchCtx<'_>,
    round: usize,
    role: &str,
    session: i64,
    prompt: &str,
    rewind_pending: bool,
    branch_log: &mut BranchLog,
) -> Result<(std::result::Result<driver::TurnResult, Vec<String>>, i64)> {
    let branch_id = ctx.branch.branch_id.clone();
    let exp_name = ctx.exp_name.to_string();
    let retries = ctx.branch.spec.retries;
    let prompt = prompt.to_string();
    let role = role.to_string();
    let label_prefix = format!("{exp_name}/{branch_id}/{role} [UNPARSED r{round}");
    let fail_label = format!("{exp_name}/{branch_id}/{role} [UNPARSED r{round}]");
    let job = move |conn: &mut WorkerConn| {
        let mut sid = session;
        let mut fail_events = Vec::new();
        if rewind_pending {
            let failure = driver::last_reask_failure(conn, sid)?;
            sid = driver::recover_failed_turn(conn, sid, &failure, &fail_label)?;
        }
        let outcome = retry_with_rewind(
            conn,
            round,
            &role,
            &label_prefix,
            retries,
            &mut sid,
            &mut fail_events,
            |c, s| driver::run_turn(c, s, &prompt),
        )?;
        Ok((outcome, sid, fail_events))
    };
    let mut results = ctx.pool.execute_batch(vec![job], "retry")?;
    let (outcome, sid, fail_events) = results.pop().expect("one retry job");
    branch_log.write_events(&fail_events)?;
    Ok((outcome, sid))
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

// Run a judge-invoked dynamic probe: ask this round's questions per target then rewind, recording answers keyed by role; answers/probe_done resume a paused probe without repeats.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_dynamic_probe(
    ctx: &BranchCtx<'_>,
    round: usize,
    who: &BTreeSet<String>,
    ask: &[String],
    times: usize,
    sessions: &mut BTreeMap<String, i64>,
    answers: &mut BTreeMap<String, Vec<RecordRef>>,
    probe_done: &mut BTreeSet<ProbeKey>,
    branch_log: &mut BranchLog,
) -> Result<Vec<ExhaustedRole>> {
    let targets: Vec<(String, i64)> = who
        .iter()
        .filter_map(|name| sessions.get(name).map(|id| (name.clone(), *id)))
        .collect();
    let branch_id = ctx.branch.branch_id.clone();
    let exp_name = ctx.exp_name.to_string();
    let retries = ctx.branch.spec.retries;
    let times = times.max(1);
    let jobs: Vec<_> = targets
        .into_iter()
        .map(|(name, mut sid)| {
            let ask = ask.to_vec();
            let done_snapshot = probe_done.clone();
            let label_prefix = format!("{exp_name}/{branch_id}/{name} [FAIL probe r{round}");
            move |conn: &mut WorkerConn| {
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
                        if done_snapshot.contains(&key) {
                            continue;
                        }
                        match retry_with_rewind(
                            conn,
                            round,
                            &name,
                            &label_prefix,
                            retries,
                            &mut sid,
                            &mut fail_events,
                            |c, s| driver::probe_turn(c, s, question),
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
            }
        })
        .collect();

    let mut exhausted = Vec::new();
    ctx.pool.execute_stream(
        jobs,
        "probe",
        |(name, sid, records, fails, failed_attempts)| {
            sessions.insert(name.clone(), sid);
            branch_log.write_events(&fails)?;
            let slot = answers.entry(name.clone()).or_default();
            for (key, rec) in records {
                let record_ref = branch_log.write_probe(&rec)?;
                slot.push(record_ref);
                probe_done.insert(key);
            }
            if let Some(attempts) = failed_attempts {
                exhausted.push(ExhaustedRole {
                    role: format!("{name} (probe)"),
                    attempts,
                });
            }
            Ok(())
        },
    )?;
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
    let branch_id = ctx.branch.branch_id.clone();
    let exp_name = ctx.exp_name.to_string();
    let retries = ctx.branch.spec.retries;
    let jobs: Vec<_> = targets
        .into_iter()
        .map(|(who, mut sid)| {
            let questions = probe.ask.clone();
            let times = probe.times;
            let done_snapshot = probe_done.clone();
            let label_prefix = format!("{exp_name}/{branch_id}/{who} [FAIL probe r{round}");
            move |conn: &mut WorkerConn| {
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
                        if done_snapshot.contains(&key) {
                            continue;
                        }
                        match retry_with_rewind(
                            conn,
                            round,
                            &who,
                            &label_prefix,
                            retries,
                            &mut sid,
                            &mut fail_events,
                            |c, s| driver::probe_turn(c, s, question),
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
                                return Ok((who, sid, records, keys, fail_events, Some(attempts)));
                            }
                        }
                    }
                }
                Ok((who, sid, records, keys, fail_events, None))
            }
        })
        .collect();

    let mut exhausted = Vec::new();
    ctx.pool.execute_stream(
        jobs,
        "probe",
        |(who, sid, records, keys, fails, failed_attempts)| {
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
            Ok(())
        },
    )?;
    Ok(exhausted)
}

// Run one IPC operation with up to `retries` fail-rewind-and-tag attempts, preserving prefix cache.
#[allow(clippy::too_many_arguments)]
fn retry_with_rewind<T, F>(
    conn: &mut WorkerConn,
    round: usize,
    who: &str,
    label_prefix: &str,
    retries: usize,
    session_id: &mut i64,
    fail_events: &mut Vec<EventRecord>,
    mut op: F,
) -> Result<std::result::Result<T, Vec<String>>>
where
    F: FnMut(&mut WorkerConn, i64) -> std::result::Result<T, TurnFailure>,
{
    let max_attempts = retries.saturating_add(1);
    let mut errors = Vec::new();

    for attempt in 1..=max_attempts {
        match op(conn, *session_id) {
            Ok(val) => return Ok(Ok(val)),
            Err(failure) => {
                let failed_session = *session_id;
                let fail_label = format!("{label_prefix}#{attempt}]");
                let next_session = driver::recover_failed_turn(
                    conn,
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
        if attempt < max_attempts {
            std::thread::sleep(Duration::from_secs((attempt as u64).min(4)));
        }
    }
    Ok(Err(errors))
}
