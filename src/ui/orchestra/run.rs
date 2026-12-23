// Experiment conductor: branch fan-out, judge-driven RPC dispatch loop, and checkpoint resume.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::ipc::endpoint::Endpoint;
use crate::ui::session::Session;

use super::checkpoint::{Checkpoint, PendingCall, UndeliveredEvent};
use super::exec;
use super::flow::{
    BranchOutcome, ParsedCall, PauseReport, build_wake_turns, execute_pending_call, parse_call,
    pause_on_inference_exhausted, pause_on_judge_error, undelivered_label,
};
use super::log::{self, BranchLog, EventRecord, IndexRecord};
use super::runtime::judge::{EngineEvent, Judge};
use super::runtime::pool::Pool;
use super::spec::{self, BranchSpec, Experiment};
use super::web::WebViewer;

// Options for `mypi conduct <file>.orchestrator.yml|.orch.yml [--web] [--resume <dir>]`.
#[derive(Debug, Default, Clone)]
pub struct Options {
    pub web: bool,
    pub resuming: bool,
}

// Resolve and guard the run directory before any database or server opens: a fresh run that finds prior data confirms and clears it only on `yes`, returning the path to aim everything at.
pub fn prepare(path: &Path, resume_dir: Option<PathBuf>, resuming: bool) -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let out_dir = match resume_dir {
        Some(dir) if dir.is_absolute() => dir,
        Some(dir) => cwd.join(dir),
        None => {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(spec::strip_spec_suffix)
                .unwrap_or("run");
            cwd.join("runs").join(name)
        }
    };
    if resuming && !out_dir.exists() {
        bail!("resume directory does not exist: `{}`", out_dir.display());
    }
    if !resuming && let Some(reason) = existing_content(&out_dir) {
        eprintln!("运行目录 `{}` 里已有内容（{reason}）。", out_dir.display());
        eprintln!("继续会把旧数据整目录覆写清空、从头开始推演。");
        eprint!("确定继续吗？输入 yes 回车继续，其它任意输入取消：");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if answer.trim() != "yes" {
            bail!("已取消，未改动任何数据。");
        }
        std::fs::remove_dir_all(&out_dir)?;
    }
    Ok(out_dir)
}

// What already sits in a run directory that a fresh (non-resume) run would overwrite.
fn existing_content(out_dir: &Path) -> Option<String> {
    if !out_dir.exists() {
        return None;
    }
    for marker in ["history.db", "index.jsonl"] {
        if out_dir.join(marker).exists() {
            return Some(marker.to_string());
        }
    }
    if let Ok(entries) = std::fs::read_dir(out_dir) {
        for entry in entries.flatten() {
            if entry.path().join("checkpoint.json").exists() {
                return Some("checkpoint.json".to_string());
            }
        }
    }
    None
}

// Minimal hook so core orchestration stays decoupled from terminal vs. web human input.
pub(crate) trait HumanInput: Send + Sync {
    fn ask(&self, role: &str, prompt: &str) -> Result<String>;
}

// Shared immutable context passed through one branch's execution helpers.
pub(crate) struct BranchCtx<'a> {
    pub exp_name: &'a str,
    pub base_dir: &'a Path,
    pub cwd: &'a Path,
    pub branch_dir: PathBuf,
    pub branch: &'a BranchSpec,
    pub pool: Pool,
    pub resuming: bool,
    pub cancel: &'a AtomicBool,
    pub human_input: Option<&'a dyn HumanInput>,
}

// Entry point for `mypi conduct <name>.orchestrator.yml|.orch.yml [--web] [--resume <dir>]`, given the run directory `prepare` already resolved and guarded.
pub fn conduct(endpoint: Endpoint, path: &Path, out_dir: PathBuf, opts: Options) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let exp = spec::load(path)?;
    let has_human = exp
        .branches
        .iter()
        .any(|b| b.spec.roles.values().any(|r| r.human));
    if has_human && !opts.web {
        bail!("experiments with `human: true` roles require `--web`");
    }
    let resuming = opts.resuming;

    if !resuming || !out_dir.join("index.jsonl").exists() {
        let rows: Vec<IndexRecord> = exp
            .branches
            .iter()
            .map(|b| IndexRecord {
                branch_id: b.branch_id.clone(),
                repeat: b.repeat_index,
                seed: b.seed,
                params: b.params.clone(),
            })
            .collect();
        log::write_index(&out_dir, &rows)?;
    }

    let viewer = if opts.web {
        let v = WebViewer::start(&exp, &out_dir)?;
        eprintln!("[orchestra web] 观战与交互页面已启动：{}", v.url());
        Some(v)
    } else {
        None
    };
    let human_input: Option<Arc<dyn HumanInput>> = viewer
        .as_ref()
        .map(|v| Arc::clone(v) as Arc<dyn HumanInput>);

    let paused = run_experiment(
        endpoint.clone(),
        &exp,
        &cwd,
        &out_dir,
        resuming,
        human_input.as_deref(),
    )?;

    if !paused.is_empty() {
        super::report::print_resume_report(path, &out_dir, &paused);
        bail!("experiment paused; fix the issue and resume with `--resume`");
    }

    // A short-lived reader carries the closing bill; the server is still serving for now.
    if let Ok(session) = Session::open(endpoint, None) {
        let _ = super::report::print_bill(&session, &out_dir, &exp);
        session.close();
        session.hang_up();
    }

    if let Some(v) = viewer {
        eprintln!(
            "[orchestra web] 实验已结束，可继续在 {} 回看（按 Ctrl+C 退出）",
            v.url()
        );
        loop {
            std::thread::park();
        }
    }
    Ok(())
}

fn run_experiment(
    endpoint: Endpoint,
    exp: &Experiment,
    cwd: &Path,
    out_dir: &Path,
    resuming: bool,
    human_input: Option<&dyn HumanInput>,
) -> Result<Vec<PauseReport>> {
    let pool = Pool::new(endpoint.clone(), exp.concurrency);
    let cancel = AtomicBool::new(false);

    let outcomes = std::thread::scope(|scope| {
        let handles = exp
            .branches
            .iter()
            .map(|branch| {
                let ctx = BranchCtx {
                    exp_name: &exp.name,
                    base_dir: &exp.base_dir,
                    cwd,
                    branch_dir: out_dir.join(&branch.branch_id),
                    branch,
                    pool: pool.clone(),
                    resuming,
                    cancel: &cancel,
                    human_input,
                };
                scope.spawn(move || run_branch(&ctx))
            })
            .collect();
        exec::join_all(handles, "branch worker")
    });
    pool.shutdown();
    let outcomes = outcomes?;

    let mut paused = Vec::new();
    for outcome in outcomes {
        if let BranchOutcome::Paused(report) = outcome {
            paused.push(report);
        }
    }
    Ok(paused)
}

fn run_branch(ctx: &BranchCtx<'_>) -> Result<BranchOutcome> {
    let role_names: Vec<String> = ctx.branch.spec.roles.keys().cloned().collect();
    let mut last: BTreeMap<String, exec::LastWake> = BTreeMap::new();

    let (mut cp, resumed_from_cp) = if ctx.resuming
        && let Some(loaded) = Checkpoint::load(&ctx.branch_dir)?
    {
        if loaded.done {
            return Ok(BranchOutcome::Done);
        }
        (loaded, true)
    } else {
        let fresh = Checkpoint {
            branch_id: ctx.branch.branch_id.clone(),
            round: 0,
            done: false,
            sessions: exec::create_role_sessions(ctx)?,
            inboxes: role_names.iter().map(|n| (n.clone(), Vec::new())).collect(),
            judge_state: Value::Null,
            pending_call: Some(PendingCall::InitBeforeProbes {
                probe_done: BTreeSet::new(),
            }),
            undelivered_event: None,
        };
        fresh.save(&ctx.branch_dir)?;
        (fresh, false)
    };

    let mut branch_log = BranchLog::open(&ctx.branch_dir, resumed_from_cp)?;
    if !resumed_from_cp {
        branch_log.write_event(&EventRecord::Round { round: 0 })?;
    }

    let mut judge = match Judge::spawn(&ctx.branch.spec.judge, ctx.base_dir) {
        Ok(j) => j,
        Err(err) => {
            return pause_on_judge_error(ctx, &mut cp, &mut branch_log, "spawn", err);
        }
    };

    if resumed_from_cp
        && let Err(err) = judge.send_event(&EngineEvent::Load {
            state: &cp.judge_state,
        })
    {
        return pause_on_judge_error(ctx, &mut cp, &mut branch_log, "load", err);
    }

    loop {
        if ctx.cancel.load(Ordering::Relaxed) {
            cp.save(&ctx.branch_dir)?;
            return Ok(BranchOutcome::Cancelled);
        }

        if let Some(pending) = cp.pending_call.take() {
            match execute_pending_call(
                ctx,
                &role_names,
                pending,
                &mut cp,
                &mut last,
                &mut branch_log,
                &mut judge,
            )? {
                super::flow::StepControl::Continue => {}
                super::flow::StepControl::Finish(outcome) => return Ok(outcome),
            }
        }

        let Some(event) = cp.undelivered_event.as_ref() else {
            bail!(
                "internal error: branch `{}` has neither pending_call nor undelivered_event",
                ctx.branch.branch_id
            );
        };
        let label = undelivered_label(event).to_string();

        let send_res = match event {
            UndeliveredEvent::Start {
                round,
                roles,
                params,
            } => judge.send_event(&EngineEvent::Start {
                round: *round,
                roles,
                params,
            }),
            UndeliveredEvent::Result {
                call,
                round,
                result,
            } => judge.send_event(&EngineEvent::Result {
                call,
                round: *round,
                result,
            }),
        };
        if let Err(err) = send_res {
            return pause_on_judge_error(ctx, &mut cp, &mut branch_log, &label, err);
        }

        let raw_call = match judge.read_call() {
            Ok(c) => c,
            Err(err) => {
                return pause_on_judge_error(ctx, &mut cp, &mut branch_log, &label, err);
            }
        };

        let parsed = match parse_call(&raw_call, &ctx.branch.spec.roles) {
            Ok(p) => p,
            Err(err) => {
                return pause_on_judge_error(ctx, &mut cp, &mut branch_log, &raw_call.call, err);
            }
        };

        // Call validated: consume undelivered event and persist updated judge state.
        cp.undelivered_event = None;
        if let Some(st) = raw_call.state {
            cp.judge_state = st;
        }

        match parsed {
            ParsedCall::Say { to, text } => {
                branch_log.write_event(&EventRecord::Say {
                    round: cp.round,
                    to: to.clone(),
                    text: text.clone(),
                })?;
                if to == "all" {
                    for name in &role_names {
                        cp.inboxes
                            .entry(name.clone())
                            .or_default()
                            .push(text.clone());
                    }
                } else {
                    cp.inboxes.entry(to).or_default().push(text);
                }
                cp.undelivered_event = Some(UndeliveredEvent::Result {
                    call: "say".to_string(),
                    round: cp.round,
                    result: json!({}),
                });
                cp.save(&ctx.branch_dir)?;
            }
            ParsedCall::Log { data } => {
                branch_log.write_event(&EventRecord::Log {
                    round: cp.round,
                    data,
                })?;
                cp.undelivered_event = Some(UndeliveredEvent::Result {
                    call: "log".to_string(),
                    round: cp.round,
                    result: json!({}),
                });
                cp.save(&ctx.branch_dir)?;
            }
            ParsedCall::Wake(wake_map) => {
                let turns = build_wake_turns(&mut cp.inboxes, wake_map);
                branch_log.write_event(&EventRecord::Wake {
                    round: cp.round,
                    who: turns.keys().cloned().collect(),
                })?;
                cp.pending_call = Some(PendingCall::Wake {
                    turns,
                    replies: BTreeMap::new(),
                });
                cp.save(&ctx.branch_dir)?;
            }
            ParsedCall::Probe(request) => {
                let who: BTreeSet<String> = request.who.into_iter().collect();
                branch_log.write_event(&EventRecord::Log {
                    round: cp.round,
                    data: json!({
                        "kind": "probe_request",
                        "who": who.iter().collect::<Vec<_>>(),
                        "ask": request.ask,
                    }),
                })?;
                cp.pending_call = Some(PendingCall::Probe {
                    who,
                    ask: request.ask,
                    times: request.times,
                    answers: BTreeMap::new(),
                    probe_done: BTreeSet::new(),
                });
                cp.save(&ctx.branch_dir)?;
            }
            ParsedCall::NextRound => {
                cp.pending_call = Some(PendingCall::NextRound {
                    advanced: false,
                    probe_done: BTreeSet::new(),
                });
                cp.save(&ctx.branch_dir)?;
            }
            ParsedCall::Retry { role } => {
                let missing_session = cp.sessions.get(&role).copied();
                let replay = last.get(&role).cloned();
                let (Some(session), Some(last_wake)) = (missing_session, replay) else {
                    cp.undelivered_event = Some(UndeliveredEvent::Result {
                        call: "retry".to_string(),
                        round: cp.round,
                        result: json!({"error": format!("role `{role}` has no wake to re-ask")}),
                    });
                    cp.save(&ctx.branch_dir)?;
                    continue;
                };
                let outcome =
                    exec::retry_one(ctx, cp.round, &role, session, &last_wake, &mut branch_log)?;
                match outcome {
                    Ok((res, new_session)) => {
                        let reply = branch_log.write_event(&EventRecord::Reply {
                            round: cp.round,
                            from: role.clone(),
                            text: res.reply,
                        })?;
                        cp.sessions.insert(role.clone(), new_session);
                        last.insert(
                            role.clone(),
                            exec::LastWake {
                                prompt: last_wake.prompt,
                            },
                        );
                        branch_log.write_event(&EventRecord::Unparsed {
                            round: cp.round,
                            who: role.clone(),
                        })?;
                        let mut replies = BTreeMap::new();
                        replies.insert(role.clone(), reply);
                        cp.undelivered_event = Some(UndeliveredEvent::Result {
                            call: "retry".to_string(),
                            round: cp.round,
                            result: json!({
                                "file": ctx.branch_dir.join("events.jsonl"),
                                "replies": replies,
                            }),
                        });
                        cp.save(&ctx.branch_dir)?;
                    }
                    Err(attempts) => {
                        return pause_on_inference_exhausted(
                            ctx,
                            &mut cp,
                            &mut branch_log,
                            "retry",
                            vec![exec::ExhaustedRole {
                                role: role.clone(),
                                attempts,
                            }],
                        );
                    }
                }
            }
            ParsedCall::Stop => {
                cp.pending_call = Some(PendingCall::Stop {
                    probe_done: BTreeSet::new(),
                });
                cp.save(&ctx.branch_dir)?;
            }
        }
    }
}
