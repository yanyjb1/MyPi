// The `browser` tool: fold a call into three fields, then hand it to the browser domain.

use std::path::Path;

use anyhow::{Result, anyhow};
use serde_json::Value;

use super::super::contract::env::Env;
use super::super::contract::output::ToolOutput;
use super::super::contract::view::CallRecord;
use super::super::fs::lang;
use super::super::spec::{Args, Kind, Param, Tool, ToolProgress};
use super::super::summary;

const TYPE: usize = 0;
const TARGET: usize = 1;
const VALUE: usize = 2;

// Every operation; the schema and the dispatch read this one list.
const OPS: &[&str] = &[
    "read",
    "open",
    "click",
    "fill",
    "double_click",
    "drag",
    "select",
    "scroll",
    "eval",
    "screenshot",
];

const PARAMS: &[Param] = &[
    Param::req("type", Kind::Choice(OPS), "Which operation this is."),
    Param::new(
        "target",
        Kind::Text,
        "The thing acted on: a URL for read/open, or \"operable\" for read to list the current \
         page's every control in full, a CSS selector for click/double_click/fill/select/drag (the \
         source to grab)/screenshot (the element to clip), and \"main\" for eval to run in the \
         page's own world.",
    ),
    Param::new(
        "value",
        Kind::Text,
        "The operation's payload: the text for fill/select, the destination selector for drag, the \
         pixels for scroll (600 by default), the JavaScript for eval, and \"dom\" (or \"raw\") for read \
         to answer the DOM file instead of Markdown.",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "browser",
    about: "Drive the session's work tab of a real browser through one operation: read a page as \
            Markdown or its DOM, open a URL, click, type, drag, scroll, evaluate JavaScript, or \
            screenshot. Search lives in `search`.",
    fields: "read: target is URL or \"operable\" (blank = current tab); value \"dom\" returns DOM \
             instead of Markdown. open: target is URL (blank = blank tab). click/double_click/\
             fill/select: target is CSS selector; fill/select take text in value. drag: target is \
             source selector, value is destination selector. scroll: value is pixels (default 600). \
             eval: value is JS, target \"main\" runs in page world. screenshot: target is element \
             selector (blank = full page).",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let op = args.choice(TYPE)?;
    let target = args.opt_str(TARGET)?.filter(|t| !t.trim().is_empty());
    let value = args.opt_str(VALUE)?.filter(|v| !v.trim().is_empty());
    let a = translate(&op, target, value)?;
    // Only an eval script has code for the spans to colour.
    let memo: Option<Value> = match op.as_str() {
        "eval" => a
            .value
            .as_ref()
            .and_then(Value::as_str)
            .and_then(|script| lang::code_memo(Path::new("eval.js"), script))
            .and_then(|painted| serde_json::from_str(&painted).ok()),
        _ => None,
    };
    let text = crate::browser::run(
        &env.defaults.browser,
        &a,
        env.session,
        &env.defaults.rules,
        &env.stop,
    )?;
    let mut out = ToolOutput::text(text);
    out.memo = memo;
    Ok(out)
}

// The three fields folded into the domain's input: only the fields an operation reads are filled.
fn translate(
    op: &str,
    target: Option<String>,
    value: Option<String>,
) -> Result<crate::browser::WebArgs> {
    let mut args = crate::browser::WebArgs {
        op: op.to_string(),
        url: None,
        raw: false,
        operable: false,
        query: None,
        provider: None,
        pages: 1,
        selector: None,
        value: None,
        full_page: false,
        main: false,
    };
    // A read takes "operable" as its target to list every control on the current page in full.
    if op == "read"
        && target
            .as_deref()
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("operable"))
    {
        args.operable = true;
    }
    // A read asks for the DOM file with "dom" (or "raw"); any other value is a mistake.
    if op == "read"
        && let Some(v) = value.as_deref()
    {
        let trimmed = v.trim();
        if trimmed.eq_ignore_ascii_case("dom") || trimmed.eq_ignore_ascii_case("raw") {
            args.raw = true;
        } else {
            return Err(anyhow!(
                "`read` only accepts `value` as \"dom\" (or omit it for Markdown), got {trimmed:?}"
            ));
        }
    }
    match op {
        "read" if args.operable => {}
        "read" | "open" => args.url = target,
        "click" | "double_click" => args.selector = target,
        "fill" | "select" | "drag" => {
            args.selector = target;
            args.value = value.map(Value::from);
        }
        "scroll" => {
            let pixels = match value {
                Some(text) => text.trim().parse::<i64>().map_err(|_| {
                    anyhow!("`scroll` needs value to be a whole number of pixels, got {text:?}")
                })?,
                None => 600,
            };
            args.value = Some(Value::from(pixels));
        }
        "eval" => {
            if let Some(t) = target.as_deref() {
                let trimmed = t.trim();
                if trimmed.eq_ignore_ascii_case("main") {
                    args.main = true;
                } else {
                    return Err(anyhow!(
                        "`eval` only accepts `target` as \"main\" (or omit it for isolated world), got {trimmed:?}"
                    ));
                }
            }
            args.value = value.map(Value::from);
        }
        "screenshot" => {
            args.full_page = target.is_none();
            args.selector = target;
        }
        _ => unreachable!("Args::choice validates type"),
    }
    Ok(args)
}

// One line for a history listing: the operation and the argument that locates it.
fn summary(call: &CallRecord) -> String {
    let op = summary::field(call, "type").unwrap_or_default();
    let target = summary::field(call, "target").filter(|t| !t.trim().is_empty());
    let value = summary::field(call, "value").filter(|v| !v.trim().is_empty());
    let at = match op.as_str() {
        "read" => target.unwrap_or_else(|| "page".to_string()),
        "open" => target.unwrap_or_default(),
        "click" | "double_click" | "fill" | "select" => target.unwrap_or_default(),
        "drag" => match (target, value) {
            (Some(from), Some(to)) => format!("{from} -> {to}"),
            (from, to) => from.or(to).unwrap_or_default(),
        },
        "eval" => value.unwrap_or_default(),
        "scroll" => value.map(|v| format!("{v}px")).unwrap_or_default(),
        "screenshot" => target.unwrap_or_default(),
        _ => String::new(),
    };
    if at.trim().is_empty() {
        summary::flat(&op)
    } else {
        summary::flat(&format!("{op} {at}"))
    }
}
