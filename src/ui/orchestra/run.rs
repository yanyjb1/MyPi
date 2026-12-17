// Experiment conductor: branch fan-out, tick loop, external script driving, and checkpoint resume.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::ipc::endpoint::Endpoint;

use super::checkpoint::Checkpoint;
use super::exec::{self, ExhaustedRole};
use super::log::{self, BranchLog, EventRecord, IndexRecord};
use super::narrate::{self, Narrator};
use super::runtime::judge::{Judge, JudgeInput};
use super::runtime::pool::Pool;
use super::spec::{self, BranchSpec, Experiment};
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

enum BranchOutcome {
    Done,
    Cancelled,
    Exhausted(Vec<ExhaustedRole>),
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

    let exhausted = run_experiment(
        endpoint,
        &exp,
        &cwd,
        &out_dir,
        resuming,
        human_input.as_deref(),
    )?;

    if !exhausted.is_empty() {
        print_resume_report(path, &out_dir, &exhausted);
        bail!("experiment paused after exhausting retries; resume with `--resume`");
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

fn print_resume_report(spec_path: &Path, out_dir: &Path, exhausted: &[ExhaustedRole]) {
    let mut err = std::io::stderr().lock();
    let _ = writeln!(
        err,
        "\n==================== 推演因连续报错已暂停 ===================="
    );
    for item in exhausted {
        let _ = writeln!(
            err,
            "分支 `{}` 第 {} 回合，角色 `{}` 在 {} 次尝试后仍失败：",
            item.branch_id,
            item.tick,
            item.role,
            item.attempts.len()
        );
        for (i, msg) in item.attempts.iter().enumerate() {
            let _ = writeln!(err, "  [尝试 {}] {msg}", i + 1);
        }
    }
    let _ = writeln!(
        err,
        "\n已完成的历史上下文和同轮其余角色回复已保存至断点，失败会话已回滚并标记 [FAIL]。"
    );
    let _ = writeln!(err, "检查网关或余额后，可执行以下命令从失败处原样续跑：");
    let _ = writeln!(
        err,
        "  mypi conduct {} --resume {}",
        spec_path.display(),
        out_dir.display()
    );
    let _ = writeln!(
        err,
        "=============================================================="
    );
}

fn run_experiment(
    endpoint: Endpoint,
    exp: &Experiment,
    cwd: &Path,
    out_dir: &Path,
    resuming: bool,
    human_input: Option<&dyn HumanInput>,
) -> Result<Vec<ExhaustedRole>> {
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

    let mut exhausted = Vec::new();
    for outcome in outcomes {
        if let BranchOutcome::Exhausted(items) = outcome {
            exhausted.extend(items);
        }
    }
    Ok(exhausted)
}

fn run_branch(ctx: &BranchCtx<'_>) -> Result<BranchOutcome> {
    let role_names: Vec<String> = ctx.branch.spec.roles.keys().cloned().collect();
    let narrator = Narrator::new(ctx.branch.spec.narrate.clone());

    let (mut cp, append_log) = if ctx.resuming
        && let Some(loaded) = Checkpoint::load(&ctx.branch_dir)?
    {
        if loaded.done {
            return Ok(BranchOutcome::Done);
        }
        (loaded, true)
    } else {
        let fresh = Checkpoint {
            branch_id: ctx.branch.branch_id.clone(),
            next_tick: 0,
            done: false,
            sessions: exec::create_role_sessions(ctx)?,
            inboxes: role_names.iter().map(|n| (n.clone(), Vec::new())).collect(),
            next_wake: None,
            judge_opened: false,
            judge_state: Value::Null,
            pending_turns: BTreeMap::new(),
            completed_replies: BTreeMap::new(),
            tick_inferred: false,
        };
        fresh.save(&ctx.branch_dir)?;
        (fresh, false)
    };

    let mut branch_log = BranchLog::open(&ctx.branch_dir, append_log)?;
    let mut judge = match &ctx.branch.spec.judge {
        Some(cmd) => Some(Judge::spawn(
            cmd,
            ctx.base_dir,
            &ctx.branch.branch_id,
            ctx.branch.seed,
        )?),
        None => None,
    };

    if let Some(j) = judge.as_mut()
        && !cp.judge_opened
    {
        cp.judge_opened = true;
        if step_judge(
            j,
            0,
            0,
            &role_names,
            &BTreeMap::new(),
            ctx,
            &mut cp,
            &mut branch_log,
        )? {
            return finish_branch(0, &ctx.branch_dir, &mut cp, &mut branch_log);
        }
        cp.save(&ctx.branch_dir)?;
    }

    while cp.next_tick < ctx.branch.spec.max_ticks {
        if ctx.cancel.load(Ordering::Relaxed) {
            cp.save(&ctx.branch_dir)?;
            return Ok(BranchOutcome::Cancelled);
        }
        let tick = cp.next_tick;

        if !cp.tick_inferred && cp.pending_turns.is_empty() {
            let deliveries = narrator.deliver_for(tick, &role_names);
            for d in &deliveries {
                branch_log.write_event(&EventRecord::Narrate {
                    tick,
                    to: d.to.clone(),
                    text: d.text.clone(),
                })?;
            }
            narrate::enqueue(&mut cp.inboxes, &deliveries);

            cp.pending_turns = build_tick_turns(&mut cp.inboxes, cp.next_wake.take());
            cp.completed_replies.clear();
            branch_log.write_event(&EventRecord::Tick {
                tick,
                wake: cp.pending_turns.keys().cloned().collect(),
            })?;
            cp.save(&ctx.branch_dir)?;
        }

        if !cp.tick_inferred {
            if !cp.pending_turns.is_empty() {
                let batch = exec::infer_tick(ctx, tick, &cp.sessions, &cp.pending_turns)?;
                cp.sessions.extend(batch.sessions);
                branch_log.write_events(&batch.fail_events)?;
                for (role, text) in batch.replies {
                    branch_log.write_event(&EventRecord::Reply {
                        tick,
                        from: role.clone(),
                        text: text.clone(),
                    })?;
                    cp.pending_turns.remove(&role);
                    cp.completed_replies.insert(role, text);
                }
                if !batch.exhausted.is_empty() {
                    cp.save(&ctx.branch_dir)?;
                    ctx.cancel.store(true, Ordering::Relaxed);
                    return Ok(BranchOutcome::Exhausted(batch.exhausted));
                }
            }
            cp.tick_inferred = true;
            cp.save(&ctx.branch_dir)?;
        }

        if let Some(probe) = &ctx.branch.spec.probe
            && probe.at.contains(&tick)
        {
            let probe_exhausted =
                exec::run_probes(ctx, tick, probe, &mut cp.sessions, &mut branch_log)?;
            if !probe_exhausted.is_empty() {
                cp.save(&ctx.branch_dir)?;
                ctx.cancel.store(true, Ordering::Relaxed);
                return Ok(BranchOutcome::Exhausted(probe_exhausted));
            }
        }

        let mut stopped = false;
        if let Some(j) = judge.as_mut() {
            let replies = cp.completed_replies.clone();
            stopped = step_judge(
                j,
                tick + 1,
                tick,
                &role_names,
                &replies,
                ctx,
                &mut cp,
                &mut branch_log,
            )?;
        }

        cp.completed_replies.clear();
        cp.tick_inferred = false;
        cp.next_tick = tick + 1;
        if stopped {
            return finish_branch(tick, &ctx.branch_dir, &mut cp, &mut branch_log);
        }
        cp.save(&ctx.branch_dir)?;

        if judge.is_none()
            && cp.inboxes.values().all(Vec::is_empty)
            && !narrator.has_future(tick, ctx.branch.spec.max_ticks)
        {
            break;
        }
    }

    finish_branch(cp.next_tick, &ctx.branch_dir, &mut cp, &mut branch_log)
}

#[allow(clippy::too_many_arguments)]
fn step_judge(
    judge: &mut Judge,
    input_tick: usize,
    event_tick: usize,
    roles: &[String],
    replies: &BTreeMap<String, String>,
    ctx: &BranchCtx<'_>,
    cp: &mut Checkpoint,
    log: &mut BranchLog,
) -> Result<bool> {
    let cmd = judge.step(&JudgeInput {
        tick: input_tick,
        roles,
        replies,
        state: &cp.judge_state,
    })?;
    if let Some(wake) = &cmd.wake {
        for role in wake.keys() {
            if !ctx.branch.spec.roles.contains_key(role) {
                bail!("external script `wake` references unknown role `{role}`");
            }
        }
    }
    for data in cmd.events {
        log.write_event(&EventRecord::Script {
            tick: event_tick,
            data,
        })?;
    }
    cp.next_wake = cmd.wake;
    if let Some(st) = cmd.state {
        cp.judge_state = st;
    }
    Ok(cmd.stop)
}

fn finish_branch(
    tick: usize,
    branch_dir: &Path,
    cp: &mut Checkpoint,
    log: &mut BranchLog,
) -> Result<BranchOutcome> {
    cp.done = true;
    log.write_event(&EventRecord::Done { tick })?;
    cp.save(branch_dir)?;
    Ok(BranchOutcome::Done)
}

fn build_tick_turns(
    inboxes: &mut BTreeMap<String, Vec<String>>,
    wake: Option<BTreeMap<String, String>>,
) -> BTreeMap<String, String> {
    let mut turns = BTreeMap::new();
    match wake {
        Some(map) => {
            for (role, script_prompt) in map {
                let mut parts = inboxes
                    .get_mut(&role)
                    .map(|b| b.drain(..).collect::<Vec<_>>())
                    .unwrap_or_default();
                if !script_prompt.is_empty() {
                    parts.push(script_prompt);
                }
                turns.insert(role, parts.join("\n"));
            }
        }
        None => {
            for (role, box_) in inboxes {
                if !box_.is_empty() {
                    turns.insert(role.clone(), box_.drain(..).collect::<Vec<_>>().join("\n"));
                }
            }
        }
    }
    turns
}
