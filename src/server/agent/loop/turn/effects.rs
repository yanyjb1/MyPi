// Tool effects landed in one lap's commit, and the sub-sessions spawned from it.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use crate::platform::time::now_stamp;
use crate::server::agent::r#loop::pen::{self, Pen};
use crate::server::agent::r#loop::session::agent::{AgentRunner, stem};
use crate::server::agent::r#loop::session::book::{Birth, Inner};
use crate::server::agent::r#loop::session::child::State as ChildState;
use crate::server::agent::r#loop::session::config::Config;
use crate::server::agent::r#loop::session::handle::Handle;
use crate::server::agent::tools::contract::job::{JobRunner, JobSpec, Schedule};
use crate::server::agent::tools::contract::output::{Effect, ToolResult};
use crate::server::agent::tools::contract::view::Source;
use crate::server::agent::tools::registry::roster;
use crate::server::agent::tools::subagent::{FINAL, TASK};
use crate::server::storage::{Landed, Ref, RequestMeta, Row};

pub(super) struct Spawn {
    tools: Vec<String>,
    manuals: Arc<Vec<crate::server::agent::contract::message::ToolDef>>,
    cwd: std::path::PathBuf,
    start: String,
    budget: u32,
    answer: std::path::PathBuf,
    // The model this child runs on.
    model: (String, String),
    // Whether the child's model takes image parts on the wire.
    vision: bool,
    // The row that holds the child's own request archive.
    meta_at: usize,
}

// Put every effect into the lap's commit; return what still needs acting after it lands.
pub(super) fn collect(
    inner: &Inner,
    blocks: &Pen,
    results: &[ToolResult],
    config: &Config,
    parent_vision: bool,
) -> Result<(Vec<(usize, Spawn)>, Vec<pen::effect::Delete>)> {
    let mut children = Vec::new();
    let mut deletes = Vec::new();
    for result in results {
        if result.effects.is_empty() {
            continue;
        }
        let anchor = blocks
            .anchor(&result.call_id)
            .ok_or_else(|| anyhow!("no result block for call {}", result.call_id))?;
        for effect in &result.effects {
            match effect {
                Effect::Child {
                    tools,
                    cwd,
                    start,
                    max_tool_calls,
                    model: model_of,
                    answer,
                } => {
                    let (provider, model) = child_model(model_of.as_deref(), config);
                    let vision = match model_of.as_deref() {
                        Some(address) => inner.visions.get(address).copied().unwrap_or(false),
                        None => parent_vision,
                    };
                    let meta_at = blocks.len();
                    let tools = child_tools(tools);
                    let manuals = Arc::new(roster(&tools));
                    let tools_json = serde_json::to_string(&*manuals)
                        .map_err(|e| anyhow!("a child's tool manual is not JSON: {e}"))?;
                    blocks.push(vec![
                        Row::Request {
                            meta: RequestMeta {
                                model: model.clone(),
                                provider: provider.clone(),
                                system: config.system.clone(),
                                tools_json,
                                baseline_prompt: None,
                            },
                        },
                        Row::Session {
                            started_at: now_stamp(),
                            cwd: cwd.to_string_lossy().into_owned(),
                            model: Some((provider.clone(), model.clone())),
                            name: Some(stem(answer)),
                            anchor: Some(anchor),
                            meta: Some(Ref::Batch(meta_at)),
                            parent: None,
                        },
                    ]);
                    children.push((
                        meta_at + 1,
                        Spawn {
                            tools,
                            manuals,
                            cwd: cwd.clone(),
                            start: start.clone(),
                            budget: *max_tool_calls,
                            answer: answer.clone(),
                            model: (provider, model),
                            vision,
                            meta_at,
                        },
                    ));
                }
                other => {
                    let (rows, delete) = pen::effect::rows(anchor, other);
                    blocks.push(rows);
                    if let Some(delete) = delete {
                        deletes.push(delete);
                    }
                }
            }
        }
    }
    Ok((children, deletes))
}

// Launch every sub-session created by this lap's commit via the session's job service.
pub(super) fn spawn_children(
    inner: &Arc<Inner>,
    handle: &Handle,
    config: &Config,
    landed: &Landed,
    children: Vec<(usize, Spawn)>,
) -> Result<()> {
    for (at, spec) in children {
        let id = landed.ids.get(at).copied().unwrap_or(0);
        if id <= 0 {
            return Err(anyhow!("a sub-session row was not created"));
        }
        let meta = landed.ids.get(spec.meta_at).copied().unwrap_or(0);
        if meta <= 0 {
            return Err(anyhow!("a sub-session archive was not created"));
        }
        let jobs = inner
            .source
            .jobs(handle.id)
            .ok_or_else(|| anyhow!("session {} has no job service", handle.id))?;
        inner.source.attach_child(
            id,
            Arc::new(ChildState::child(spec.answer.clone(), spec.budget)),
        );
        let runner: Arc<dyn JobRunner> = Arc::new(AgentRunner::new(
            Arc::downgrade(inner),
            id,
            Birth {
                session: id,
                provider: spec.model.0,
                model: spec.model.1,
                system: config.system.clone(),
                tools: spec.tools,
                manuals: spec.manuals,
                compact: config.compact.clone(),
                effort: config.effort,
                sampling: config.sampling,
                auto_compact: None,
                vision: spec.vision,
                meta: Some(meta),
                cwd: spec.cwd,
            },
            spec.start,
            spec.answer.clone(),
        ));
        jobs.start(JobSpec {
            runner,
            schedule: Schedule::After(std::time::Duration::ZERO),
            timeout: Some(inner.task_timeout),
            output: false,
            needs_slot: true,
            kind: "agent",
            wake_on_done: true,
            target: Some(id),
            label: Some(stem(&spec.answer)),
        })?;
    }
    Ok(())
}

// A child's list: `task` is dropped silently, `final` is added because the parent never names it.
fn child_tools(tools: &[String]) -> Vec<String> {
    let mut out: Vec<String> = tools
        .iter()
        .filter(|tool| tool.as_str() != TASK.name && tool.as_str() != FINAL.name)
        .cloned()
        .collect();
    out.push(FINAL.name.to_string());
    out
}

// The model a child runs on: the one its call named, else the parent's own. The roster only hands out `provider:model` addresses, so the split cannot fail.
fn child_model(named: Option<&str>, config: &Config) -> (String, String) {
    match named.and_then(|address| address.split_once(':')) {
        Some((provider, model)) => (provider.to_string(), model.to_string()),
        None => (config.provider.clone(), config.model.clone()),
    }
}
