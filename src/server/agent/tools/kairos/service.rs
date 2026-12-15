// The `kairos` tool face: map one operation to a batch of command or text jobs.

use std::path::Path;

use std::sync::Arc;

use anyhow::{Result, bail};
use serde_json::{Value, json};

use crate::server::agent::request::contract::ItemOk;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::job::{JobHost, JobRunner, JobSpec, Schedule, Status};
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::fs::lang::code_memo;
use crate::server::agent::tools::spec::{Args, Item};

use super::command::{Command, CommandRunner};
use super::duration::parse as parse_duration;
use super::text::TextRunner;
use super::tool::{ID, TASKS, TYPE};

pub(crate) fn run(env: &mut Env, args: &Args) -> Result<ToolOutput> {
    let jobs = env
        .defaults
        .source
        .jobs(env.session)
        .ok_or_else(|| anyhow::anyhow!("`kairos` is unavailable in this session"))?;
    let op = args.choice(TYPE)?;
    match op.as_str() {
        "now" | "after" | "every" => {
            anyhow::ensure!(
                args.opt_str(ID)?.is_none(),
                "`id` is not used with type={op}"
            );
            start(env, jobs.as_ref(), args, &op)
        }
        _ => {
            // A read operation takes no tasks: the array belongs to the starting ones.
            anyhow::ensure!(
                args.objects(TASKS)?.is_empty(),
                "`tasks` is only for type=now/after/every"
            );
            match op.as_str() {
                "list" => {
                    anyhow::ensure!(
                        args.opt_str(ID)?.is_none(),
                        "`id` is not used with type=list"
                    );
                    Ok(list(jobs.as_ref()))
                }
                "status" => Ok(status(&jobs.status(&args.str(ID)?)?)),
                "result" => Ok(ToolOutput::text(jobs.result(&args.str(ID)?)?)),
                "cancel" => Ok(ToolOutput::text(jobs.cancel(&args.str(ID)?)?)),
                _ => unreachable!("Args::choice validates type"),
            }
        }
    }
}

// Start every task in the array, in order; one failure leaves the rest to start.
fn start(env: &Env, jobs: &dyn JobHost, args: &Args, op: &str) -> Result<ToolOutput> {
    let items = args.objects(TASKS)?;
    anyhow::ensure!(!items.is_empty(), "`tasks` must name at least one task");

    let mut text = String::new();
    let mut receipts: Vec<Value> = Vec::new();
    let mut outcomes: Vec<ItemOk> = Vec::new();
    let mut failed = 0usize;
    let mut started_command = false;
    for item in &items {
        match start_one(env, jobs, item, op) {
            Ok((model_receipt, ui_receipt, is_command)) => {
                started_command |= is_command;
                text.push_str(&serde_json::to_string_pretty(&model_receipt)?);
                text.push('\n');
                receipts.push(ui_receipt);
                outcomes.push(ItemOk::ok());
            }
            Err(e) => {
                if items.len() == 1 {
                    return Err(e);
                }
                failed += 1;
                // Keep one slot per item, so a card can still index receipts by position.
                receipts.push(Value::Null);
                text.push_str(&format!("[{}] {e:#}\n", item.label()));
                outcomes.push(ItemOk::failed(format!("{e:#}")));
            }
        }
    }

    let mut produced = ToolOutput::with_memo(text.trim_end().to_string(), Value::Array(receipts));
    produced.items = outcomes;
    if failed > 0 {
        produced = produced.failure(format!("{failed} of {} tasks not started", items.len()));
    }
    if started_command {
        // A command job is a shell by another name: nothing this batch read of the tree answers for it once one may run.
        env.run.lang.clear();
    }
    Ok(produced)
}

fn start_one(env: &Env, jobs: &dyn JobHost, item: &Item, op: &str) -> Result<(Value, Value, bool)> {
    let kind = item.choice("kind")?;
    if op == "now" && kind != "command" {
        bail!("`text` runs on `after` or `every` only; `now` has nothing to wait for");
    }
    let schedule = match op {
        "now" => {
            reject_item_field(item, "delay", "type=now")?;
            reject_item_field(item, "expr", "type=now")?;
            Schedule::Now
        }
        "after" => {
            reject_item_field(item, "expr", "type=after")?;
            Schedule::After(parse_duration(&item.text("delay")?)?)
        }
        _ => {
            reject_item_field(item, "delay", "type=every")?;
            Schedule::Every {
                expr: item.text("expr")?,
                count: count(item)?,
            }
        }
    };

    let mut coords = None;
    let is_command = kind == "command";
    let spec = match kind.as_str() {
        "command" => {
            let content = item.text("content")?;
            coords = code_memo(Path::new("command.sh"), &content);
            let command = Command::prepare(env, &content)?;
            let runner: Arc<dyn JobRunner> = Arc::new(CommandRunner::new(
                command,
                env.defaults.shell.backend.clone(),
            ));
            JobSpec {
                runner,
                schedule,
                timeout: timeout(item)?,
                output: true,
                needs_slot: true,
                kind: "command",
                wake_on_done: true,
                target: None,
                label: None,
            }
        }
        "text" => {
            reject_item_field(item, "timeout", "kind=text")?;
            JobSpec {
                runner: Arc::new(TextRunner {
                    text: item.text("content")?,
                }),
                schedule,
                timeout: None,
                output: false,
                needs_slot: false,
                kind: "text",
                wake_on_done: true,
                target: None,
                label: None,
            }
        }
        _ => unreachable!("Item::choice validates kind"),
    };
    let receipt = jobs.start(spec)?;
    let model_receipt = json!({
        "id": &receipt.id,
        "kind": kind,
        "at": receipt.at,
    });
    let mut ui_receipt = model_receipt.clone();
    if let Some(coords) = coords {
        ui_receipt["memo"] = serde_json::from_str(&coords)?;
    }
    Ok((model_receipt, ui_receipt, is_command))
}

fn reject_item_field(item: &Item, field: &str, context: &str) -> Result<()> {
    anyhow::ensure!(
        item.opt_str(field)?.is_none(),
        "`{}.{field}` is not used with {context}",
        item.label()
    );
    Ok(())
}

fn timeout(item: &Item) -> Result<Option<std::time::Duration>> {
    item.opt_str("timeout")?
        .map(|text| parse_duration(&text))
        .transpose()
}

fn count(item: &Item) -> Result<Option<u32>> {
    match item.int("count")? {
        -1 => Ok(None),
        n if n > 0 => Ok(Some(n as u32)),
        _ => bail!("`{}.count` must be positive or -1", item.label()),
    }
}

fn list(jobs: &dyn JobHost) -> ToolOutput {
    let rows: Vec<Value> = jobs
        .list()
        .into_iter()
        .map(|row| {
            json!({
                "id": &row.id,
                "kind": &row.kind,
                "state": &row.state,
                "bytes": row.bytes,
                "label": &row.label,
            })
        })
        .collect();
    memo(Value::Array(rows))
}

fn status(status: &Status) -> ToolOutput {
    memo(json!({
        "id": &status.id,
        "state": &status.state,
        "exit": status.exit,
        "duration": status.duration,
        "bytes": status.bytes,
        "truncated": status.truncated,
        "next": status.next.map(stamp),
        "remaining": status.remaining,
        "skipped": status.skipped,
        "label": &status.label,
        "rounds": status.rounds,
    }))
}

fn memo(value: Value) -> ToolOutput {
    let text = serde_json::to_string_pretty(&value).unwrap_or_default();
    ToolOutput::with_memo(text, value)
}

fn stamp(unix: i64) -> String {
    let (y, m, d, h, min, s) = crate::platform::time::local_parts(unix);
    format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}")
}
