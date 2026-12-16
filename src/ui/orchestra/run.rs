// Experiment driver: branch fan-out, tick barrier loop, probe execution, and graceful termination.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};

use crate::ipc::endpoint::Endpoint;

use super::driver;
use super::judge::{self, Judge, JudgeInput};
use super::log::{self, BranchLog, EventRecord, IndexRecord, ProbeRecord};
use super::narrate::Narrator;
use super::pool::Pool;
use super::spec::{self, BranchSpec, Experiment, ProbeSpec, RoleSpec};
use super::web::WebHub;
use super::world::World;

// Entry point for `mypi run <name>.orchestrator.yml [--web]`.
pub fn run(endpoint: Endpoint, path: &Path, web: bool) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let exp = spec::load(path)?;
    let out_dir = cwd.join("runs").join(&exp.name);
    let hub = if web {
        let h = WebHub::start(&exp)?;
        eprintln!("[orchestra web] 观战与交互页面已启动：{}", h.url());
        Some(h)
    } else {
        None
    };
    let res = run_experiment(endpoint, &exp, &cwd, &out_dir, hub.as_ref());
    if let Some(h) = hub {
        h.push_done();
        if res.is_ok() {
            eprintln!(
                "[orchestra web] 实验已结束，可继续在 {} 回看（按 Ctrl+C 退出）",
                h.url()
            );
            loop {
                std::thread::park();
            }
        }
    }
    res
}

fn run_experiment(
    endpoint: Endpoint,
    exp: &Experiment,
    cwd: &Path,
    out_dir: &Path,
    hub: Option<&Arc<WebHub>>,
) -> Result<()> {
    let index_rows: Vec<IndexRecord<'_>> = exp
        .branches
        .iter()
        .map(|b| IndexRecord {
            branch_id: &b.branch_id,
            repeat: b.repeat_index,
            seed: b.seed,
            params: &b.params,
        })
        .collect();
    log::write_index(out_dir, &index_rows)?;

    let pool = Pool::new(exp.concurrency);
    let results: Vec<Result<()>> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(exp.branches.len());
        for branch in &exp.branches {
            let ep = endpoint.clone();
            let pool = pool.clone();
            let exp_name = exp.name.as_str();
            let base_dir = exp.base_dir.as_path();
            let branch_dir = out_dir.join(&branch.branch_id);
            let branch_hub = hub.cloned();
            handles.push(scope.spawn(move || {
                run_branch(
                    ep,
                    exp_name,
                    base_dir,
                    cwd,
                    &branch_dir,
                    branch,
                    &pool,
                    branch_hub.as_deref(),
                )
            }));
        }
        handles
            .into_iter()
            .map(|h| match h.join() {
                Ok(res) => res,
                Err(_) => anyhow::bail!("branch worker thread panicked"),
            })
            .collect()
    });

    for res in results {
        res?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_branch(
    endpoint: Endpoint,
    exp_name: &str,
    base_dir: &Path,
    cwd: &Path,
    branch_dir: &Path,
    branch: &BranchSpec,
    pool: &Pool,
    hub: Option<&WebHub>,
) -> Result<()> {
    let cards = load_cards(base_dir, branch)?;
    let mut sessions = create_role_sessions(endpoint.clone(), exp_name, cwd, branch, &cards, pool)?;
    let mut branch_log = BranchLog::open(branch_dir)?;
    let narrator = Narrator::compile(&branch.spec.narrate)?;
    let mut world = World::new(&branch.spec, branch.seed);
    let mut judge = match &branch.spec.judge {
        Some(cmd) => Some(Judge::spawn(cmd, base_dir, &branch.branch_id, branch.seed)?),
        None => None,
    };
    let mut next_wake: Option<(Vec<String>, bool)> = None;

    // Tick 0 opens with factual self/circle/acquaintance introductions for every role.
    world.seed_intro();

    for tick in 0..=branch.spec.max_ticks {
        let mut events: Vec<EventRecord> = Vec::new();
        world.apply_scheduled_narrate(tick, &narrator, &mut events);

        let (wake_list, force_wake) = match &next_wake {
            Some((list, force)) => (Some(list.as_slice()), *force),
            None if !branch.spec.order.is_empty() => {
                let idx = tick % branch.spec.order.len();
                (Some(&branch.spec.order[idx..=idx]), false)
            }
            None => (None, false),
        };
        let snapshots = world.take_snapshots(wake_list, force_wake);
        if let Some(h) = hub {
            let waking: Vec<String> = snapshots.iter().map(|(name, _)| name.clone()).collect();
            h.push_tick(tick, &waking);
        }
        let replies = if !snapshots.is_empty() {
            let replies = infer_tick(
                &endpoint,
                &sessions,
                &branch.spec.roles,
                snapshots,
                pool,
                hub,
            )?;
            world.settle_outbox(tick, replies.clone(), &narrator, &mut events);
            replies
        } else {
            Vec::new()
        };

        let mut judge_stop = false;
        if let Some(j) = judge.as_mut() {
            let input = JudgeInput {
                tick,
                replies: judge::summarize_replies(&replies),
                circles: world.circle_members(),
            };
            let cmd = j.step(&input)?;
            for leave in &cmd.leave {
                world.apply_leave(tick, leave, &mut events);
            }
            for join in &cmd.join {
                world.apply_join(tick, join, &mut events);
            }
            for say in &cmd.say {
                world.apply_say(tick, &say.to, &say.text, &mut events);
            }
            next_wake = cmd.wake.map(|w| (w, true));
            judge_stop = cmd.stop;
        }

        if !events.is_empty() {
            branch_log.write_events(&events)?;
            if let Some(h) = hub {
                for ev in &events {
                    h.push_event(ev);
                }
            }
        }

        if let Some(probe) = &branch.spec.probe
            && probe.at.contains(&tick)
        {
            run_probes(
                &endpoint,
                tick,
                probe,
                &mut sessions,
                pool,
                &mut branch_log,
                hub,
            )?;
        }

        if judge_stop {
            break;
        }
        if judge.is_none()
            && tick < branch.spec.max_ticks
            && world.all_inboxes_empty()
            && !narrator.has_future_scheduled(tick, branch.spec.max_ticks)
        {
            break;
        }
    }

    Ok(())
}

fn load_cards(base_dir: &Path, branch: &BranchSpec) -> Result<BTreeMap<String, String>> {
    let mut cards = BTreeMap::new();
    for (name, role) in &branch.spec.roles {
        let text = match &role.card {
            Some(rel) => {
                let p = resolve_card_path(base_dir, rel);
                std::fs::read_to_string(&p).with_context(|| {
                    format!(
                        "cannot read card `{}` for role `{name}` in branch `{}`",
                        p.display(),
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

fn resolve_card_path(base_dir: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

fn create_role_sessions(
    endpoint: Endpoint,
    exp_name: &str,
    cwd: &Path,
    branch: &BranchSpec,
    cards: &BTreeMap<String, String>,
    pool: &Pool,
) -> Result<BTreeMap<String, i64>> {
    let mut sessions = BTreeMap::new();
    for (role_name, role) in &branch.spec.roles {
        if role.human {
            continue;
        }
        let _permit = pool.acquire();
        let session_name = format!("{exp_name}/{}/{role_name}", branch.branch_id);
        let card_text = cards.get(role_name).map(String::as_str).unwrap_or("");
        let id = driver::create_session(
            endpoint.clone(),
            cwd,
            &session_name,
            role_name,
            role,
            card_text,
        )?;
        sessions.insert(role_name.clone(), id);
    }
    Ok(sessions)
}

fn infer_tick(
    endpoint: &Endpoint,
    sessions: &BTreeMap<String, i64>,
    roles: &BTreeMap<String, RoleSpec>,
    snapshots: Vec<(String, String)>,
    pool: &Pool,
    hub: Option<&WebHub>,
) -> Result<Vec<(String, String)>> {
    let mut ai_snapshots = Vec::new();
    let mut human_snapshots = Vec::new();
    for item in snapshots {
        if sessions.contains_key(&item.0) {
            ai_snapshots.push(item);
        } else {
            human_snapshots.push(item);
        }
    }

    let results: Vec<Result<(String, String)>> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(ai_snapshots.len());
        for (role_name, prompt) in ai_snapshots {
            let session_id = sessions[&role_name];
            let ep = endpoint.clone();
            let pool = pool.clone();
            handles.push(scope.spawn(move || {
                let _permit = pool.acquire();
                let res = driver::run_turn(ep, session_id, &prompt)
                    .with_context(|| format!("turn failed for role `{role_name}`"))?;
                Ok((role_name, res.reply))
            }));
        }
        handles
            .into_iter()
            .map(|h| match h.join() {
                Ok(res) => res,
                Err(_) => anyhow::bail!("inference thread panicked"),
            })
            .collect()
    });

    let mut out = Vec::with_capacity(results.len() + human_snapshots.len());
    for res in results {
        out.push(res?);
    }
    for (role_name, prompt) in human_snapshots {
        let default_target = roles
            .get(&role_name)
            .and_then(|r| r.default_target.as_deref());
        let reply = if let Some(h) = hub {
            let raw = h.request_human_reply(&role_name, &prompt, default_target)?;
            apply_default_target(&raw, default_target)
        } else {
            read_human_reply(&role_name, &prompt, default_target)?
        };
        out.push((role_name, reply));
    }
    Ok(out)
}

fn apply_default_target(raw: &str, default_target: Option<&str>) -> String {
    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let has_at = lines
        .iter()
        .any(|l| l.trim_start().starts_with('@') || l.trim_start().starts_with('＠'));
    if !has_at
        && let Some(target) = default_target
    {
        return format!("@{target} {}", lines.join(" "));
    }
    lines.join("\n")
}

fn read_human_reply(
    role_name: &str,
    prompt: &str,
    default_target: Option<&str>,
) -> Result<String> {
    let mut err = std::io::stderr().lock();
    writeln!(err, "\n==================== 轮到你发言（{role_name}）====================")?;
    if !prompt.trim().is_empty() {
        writeln!(err, "{prompt}")?;
        writeln!(err, "------------------------------------------------------------")?;
    }
    if let Some(target) = default_target {
        writeln!(
            err,
            "请输入你的回复（直接打字默认发到 @{target}；可多行，空行回车发送；直接回车沉默）："
        )?;
    } else {
        writeln!(err, "请输入你的回复（可多行，空行回车发送；直接回车表示保持沉默）：")?;
    }
    write!(err, "> ")?;
    err.flush()?;

    let mut stdin = std::io::stdin().lock();
    let mut lines = Vec::new();
    let mut buf = String::new();
    loop {
        buf.clear();
        let n = stdin.read_line(&mut buf).context("failed to read human input")?;
        if n == 0 {
            break;
        }
        let trimmed = buf.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            break;
        }
        lines.push(trimmed.to_string());
    }
    if lines.is_empty() {
        return Ok(String::new());
    }
    let has_at = lines
        .iter()
        .any(|l| l.trim_start().starts_with('@') || l.trim_start().starts_with('＠'));
    if !has_at
        && let Some(target) = default_target
    {
        return Ok(format!("@{target} {}", lines.join(" ")));
    }
    Ok(lines.join("\n"))
}

fn run_probes(
    endpoint: &Endpoint,
    tick: usize,
    probe: &ProbeSpec,
    sessions: &mut BTreeMap<String, i64>,
    pool: &Pool,
    branch_log: &mut BranchLog,
    hub: Option<&WebHub>,
) -> Result<()> {
    // Different roles can be probed concurrently; each role's own questions run sequentially
    // because every rewind advances that role's main-line session id.
    let targets: Vec<(String, i64)> = probe
        .who
        .iter()
        .filter_map(|who| sessions.get(who).map(|id| (who.clone(), *id)))
        .collect();

    let per_role: Vec<Result<(String, i64, Vec<ProbeRecord>)>> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(targets.len());
        for (who, mut current_session) in targets {
            let ep = endpoint.clone();
            let pool = pool.clone();
            let questions = probe.ask.clone();
            let times = probe.times;
            handles.push(scope.spawn(move || {
                let mut records = Vec::with_capacity(questions.len() * times);
                for question in &questions {
                    for attempt in 0..times {
                        let _permit = pool.acquire();
                        let res = driver::probe_turn(ep.clone(), current_session, question)
                            .with_context(|| {
                                format!("probe failed for role `{who}` at tick {tick}")
                            })?;
                        records.push(ProbeRecord {
                            tick,
                            who: who.clone(),
                            question: question.clone(),
                            attempt: attempt + 1,
                            answer: res.answer,
                            fork_session: res.fork_session,
                        });
                        current_session = res.next_main_session;
                    }
                }
                Ok((who, current_session, records))
            }));
        }
        handles
            .into_iter()
            .map(|h| match h.join() {
                Ok(res) => res,
                Err(_) => anyhow::bail!("probe thread panicked"),
            })
            .collect()
    });

    for item in per_role {
        let (who, next_session, records) = item?;
        sessions.insert(who, next_session);
        for rec in &records {
            branch_log.write_probe(rec)?;
            if let Some(h) = hub {
                h.push_probe(rec);
            }
        }
    }
    Ok(())
}
