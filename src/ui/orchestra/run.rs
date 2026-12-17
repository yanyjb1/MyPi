// Experiment conductor: branch fan-out, judge-driven RPC loop, round probes, and checkpoint resume.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::ipc::endpoint::Endpoint;

use super::checkpoint::{Checkpoint, PendingCall, UndeliveredEvent};
use super::exec::{self, ExhaustedRole};
use super::log::{self, BranchLog, EventRecord, IndexRecord};
use super::runtime::judge::{EngineEvent, Judge, JudgeError, RawJudgeCall};
use super::runtime::pool::Pool;
use super::spec::{self, BranchSpec, Experiment, ProbeWhen};
use super::web::WebViewer;

// Options for `mypi conduct <file>.orchestrator.yml [--web] [--resume <dir>]`.
#[derive(Debug, Default, Clone)]
pub struct Options {
    pub web: bool,
    pub resume: Option<PathBuf>,
}

// Minimal hook so core orchestration stays decoupled from terminal vs. web human input.
pub(crate) trait HumanInput: Send + Sync {
    fn ask(&self, role: &str, prompt: &str) -> Result<String>;
}

// Shared immutable context passed through one branch's execution helpers.
pub(crate) struct BranchCtx<'a> {
    pub endpoint: Endpoint,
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

enum PauseDetail {
    InferenceExhausted(Vec<ExhaustedRole>),
    JudgeError(String),
}

struct PauseReport {
    branch_id: String,
    round: usize,
    call: String,
    detail: PauseDetail,
}

enum BranchOutcome {
    Done,
    Cancelled,
    Paused(PauseReport),
}

enum ParsedCall {
    Say { to: String, text: String },
    Wake(BTreeMap<String, String>),
    Log { data: Value },
    NextRound,
    Stop,
}

// Entry point for `mypi conduct <name>.orchestrator.yml [--web] [--resume <dir>]`.
pub fn conduct(endpoint: Endpoint, path: &Path, opts: Options) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let exp = spec::load(path)?;
    let has_human = exp
        .branches
        .iter()
        .any(|b| b.spec.roles.values().any(|r| r.human));
    if has_human && !opts.web {
        bail!("experiments with `human: true` roles require `--web`");
    }
    let resuming = opts.resume.is_some();
    let out_dir = opts
        .resume
        .unwrap_or_else(|| cwd.join("runs").join(&exp.name));
    if resuming && !out_dir.exists() {
        bail!("resume directory does not exist: `{}`", out_dir.display());
    }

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
        endpoint,
        &exp,
        &cwd,
        &out_dir,
        resuming,
        human_input.as_deref(),
    )?;

    if !paused.is_empty() {
        print_resume_report(path, &out_dir, &paused);
        bail!("experiment paused; fix the issue and resume with `--resume`");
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

fn print_resume_report(spec_path: &Path, out_dir: &Path, paused: &[PauseReport]) {
    let mut err = std::io::stderr().lock();
    let _ = writeln!(err, "\n==================== 实验已暂停 ====================");
    for item in paused {
        let _ = writeln!(
            err,
            "分支 `{}` 第 {} 回合，调用 `{}` 失败：",
            item.branch_id, item.round, item.call
        );
        match &item.detail {
            PauseDetail::InferenceExhausted(roles) => {
                for r in roles {
                    let _ = writeln!(
                        err,
                        "  角色 `{}` 在 {} 次尝试后仍失败：",
                        r.role,
                        r.attempts.len()
                    );
                    for (i, msg) in r.attempts.iter().enumerate() {
                        let _ = writeln!(err, "    [尝试 {}] {msg}", i + 1);
                    }
                }
            }
            PauseDetail::JudgeError(msg) => {
                let _ = writeln!(err, "  judge 错误：{msg}");
            }
        }
    }
    let _ = writeln!(
        err,
        "\n已完成的历史上下文、回复与 judge 状态已保存至断点。"
    );
    let _ = writeln!(err, "修好问题后，执行以下命令从断点原样续跑：");
    let _ = writeln!(
        err,
        "  mypi conduct {} --resume {}",
        spec_path.display(),
        out_dir.display()
    );
    let _ = writeln!(err, "====================================================");
}

fn run_experiment(
    endpoint: Endpoint,
    exp: &Experiment,
    cwd: &Path,
    out_dir: &Path,
    resuming: bool,
    human_input: Option<&dyn HumanInput>,
) -> Result<Vec<PauseReport>> {
    let pool = Pool::new(exp.concurrency);
    let cancel = AtomicBool::new(false);

    let outcomes = std::thread::scope(|scope| {
        let handles = exp
            .branches
            .iter()
            .map(|branch| {
                let ctx = BranchCtx {
                    endpoint: endpoint.clone(),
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
    })?;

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

    let mut judge = match Judge::spawn(
        &ctx.branch.spec.judge,
        ctx.base_dir,
        &ctx.branch.branch_id,
        ctx.branch.seed,
    ) {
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
                &mut branch_log,
                &mut judge,
            )? {
                StepControl::Continue => {}
                StepControl::Finish(outcome) => return Ok(outcome),
            }
        }

        let Some(event) = cp.undelivered_event.clone() else {
            bail!(
                "internal error: branch `{}` has neither pending_call nor undelivered_event",
                ctx.branch.branch_id
            );
        };

        let send_res = match &event {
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
            let label = undelivered_label(&event);
            return pause_on_judge_error(ctx, &mut cp, &mut branch_log, label, err);
        }

        let raw_call = match judge.read_call() {
            Ok(c) => c,
            Err(err) => {
                let label = undelivered_label(&event);
                return pause_on_judge_error(ctx, &mut cp, &mut branch_log, label, err);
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
            ParsedCall::NextRound => {
                cp.pending_call = Some(PendingCall::NextRound {
                    advanced: false,
                    probe_done: BTreeSet::new(),
                });
                cp.save(&ctx.branch_dir)?;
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

enum StepControl {
    Continue,
    Finish(BranchOutcome),
}

fn execute_pending_call(
    ctx: &BranchCtx<'_>,
    role_names: &[String],
    pending: PendingCall,
    cp: &mut Checkpoint,
    branch_log: &mut BranchLog,
    judge: &mut Judge,
) -> Result<StepControl> {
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
                params: ctx.branch.params.clone(),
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
                    let outcome = finish_branch(
                        cp.round,
                        "max_rounds",
                        &ctx.branch_dir,
                        cp,
                        branch_log,
                    )?;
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
                    ctx,
                    cp,
                    branch_log,
                    "stop",
                    exhausted,
                )?));
            }
            judge.send_end_and_close("stop");
            let outcome = finish_branch(cp.round, "stop", &ctx.branch_dir, cp, branch_log)?;
            Ok(StepControl::Finish(outcome))
        }
    }
}

fn parse_call(
    raw: &RawJudgeCall,
    roles: &BTreeMap<String, spec::RoleSpec>,
) -> std::result::Result<ParsedCall, JudgeError> {
    let invalid = |detail: String| JudgeError::InvalidCall {
        call: raw.call.clone(),
        detail,
    };

    match raw.call.as_str() {
        "say" => {
            let obj = raw
                .args
                .as_object()
                .ok_or_else(|| invalid("`args` must be an object with `to` and `text`".into()))?;
            let to = obj
                .get("to")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("missing string field `args.to`".into()))?;
            if to != "all" && !roles.contains_key(to) {
                return Err(invalid(format!("unknown target role `{to}`")));
            }
            let text = obj
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("missing string field `args.text`".into()))?;
            Ok(ParsedCall::Say {
                to: to.to_string(),
                text: text.to_string(),
            })
        }
        "wake" => {
            let obj = raw
                .args
                .as_object()
                .ok_or_else(|| invalid("`args` must be an object mapping role -> prompt".into()))?;
            let mut map = BTreeMap::new();
            for (role, val) in obj {
                if !roles.contains_key(role) {
                    return Err(invalid(format!("unknown role `{role}`")));
                }
                let prompt = val.as_str().ok_or_else(|| {
                    invalid(format!("prompt for role `{role}` must be a string"))
                })?;
                map.insert(role.clone(), prompt.to_string());
            }
            Ok(ParsedCall::Wake(map))
        }
        "log" => {
            let obj = raw
                .args
                .as_object()
                .ok_or_else(|| invalid("`args` must be an object with `data`".into()))?;
            let data = obj
                .get("data")
                .cloned()
                .ok_or_else(|| invalid("missing field `args.data`".into()))?;
            Ok(ParsedCall::Log { data })
        }
        "next_round" => {
            if !raw.args.is_null() && !raw.args.is_object() {
                return Err(invalid("`args` must be omitted or an object".into()));
            }
            Ok(ParsedCall::NextRound)
        }
        "stop" => {
            if !raw.args.is_null() && !raw.args.is_object() {
                return Err(invalid("`args` must be omitted or an object".into()));
            }
            Ok(ParsedCall::Stop)
        }
        _ => Err(invalid(
            "unknown built-in function (expected say, wake, log, next_round, or stop)".into(),
        )),
    }
}

fn build_wake_turns(
    inboxes: &mut BTreeMap<String, Vec<String>>,
    wake: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut turns = BTreeMap::new();
    for (role, prompt) in wake {
        let mut parts = inboxes
            .get_mut(&role)
            .map(std::mem::take)
            .unwrap_or_default();
        if !prompt.is_empty() {
            parts.push(prompt);
        }
        turns.insert(role, parts.join("\n"));
    }
    turns
}

fn pause_on_judge_error(
    ctx: &BranchCtx<'_>,
    cp: &mut Checkpoint,
    branch_log: &mut BranchLog,
    call: &str,
    err: JudgeError,
) -> Result<BranchOutcome> {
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

fn pause_on_inference_exhausted(
    ctx: &BranchCtx<'_>,
    cp: &mut Checkpoint,
    branch_log: &mut BranchLog,
    call: &str,
    exhausted: Vec<ExhaustedRole>,
) -> Result<BranchOutcome> {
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

fn finish_branch(
    round: usize,
    reason: &str,
    branch_dir: &Path,
    cp: &mut Checkpoint,
    log: &mut BranchLog,
) -> Result<BranchOutcome> {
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

fn undelivered_label(event: &UndeliveredEvent) -> &str {
    match event {
        UndeliveredEvent::Start { .. } => "start",
        UndeliveredEvent::Result { call, .. } => call.as_str(),
    }
}
