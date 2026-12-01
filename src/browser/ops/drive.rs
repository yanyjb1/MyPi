// The actions: a real mouse and keyboard on the work tab, never a page script that claims a click.

use std::sync::Arc;

use anyhow::{Result, anyhow};
use serde_json::Value;

use crate::browser::WebArgs;
use crate::browser::driver::World;
use crate::browser::page::Page;
use crate::browser::tabs;
use crate::platform::stop::Stop;

pub(crate) fn run(
    setup: &crate::browser::lifecycle::Setup,
    args: &WebArgs,
    session: i64,
    stop: &Arc<Stop>,
) -> Result<String> {
    let op = args.op.as_str();
    tabs::with_work(setup, session, |page: &Page| {
        let _hook = page.end_on_stop(stop);
        match op {
            "click" => page.click(&selector(args, "click")?),
            "double_click" => page.double_click(&selector(args, "double_click")?),
            "drag" => page.drag(&selector(args, "drag")?, &text(args, "drag")?),
            "fill" => page.fill(&selector(args, "fill")?, &text(args, "fill")?),
            "select" => page.select(&selector(args, "select")?, &text(args, "select")?),
            "scroll" => page.scroll(args.value.as_ref().and_then(Value::as_i64).unwrap_or(600)),
            "eval" => {
                let expression = text(args, "eval")?;
                let world = match args.main {
                    true => World::Main,
                    false => World::Isolated,
                };
                let value = page.eval(&expression, world)?;
                Ok(match value {
                    Value::String(text) => text,
                    Value::Null => String::new(),
                    other => other.to_string(),
                })
            }
            other => Err(anyhow!(
                "unknown op {other:?}; click|double_click|drag|fill|select|scroll|eval"
            )),
        }
    })
}

fn text(args: &WebArgs, what: &str) -> Result<String> {
    args.value
        .as_ref()
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| anyhow!("{what} requires value (string)"))
}

fn selector(args: &WebArgs, what: &str) -> Result<String> {
    args.selector
        .as_deref()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("{what} requires selector"))
}
