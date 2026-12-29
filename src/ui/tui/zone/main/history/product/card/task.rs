// task: the templates, their budgets, and the variables they were handed.

use serde_json::Value;

use super::super::super::Val;
use super::super::super::row::{Row, Run};
use super::tree;
use super::{Args, State, ToolOutcome, error_under, head, item_error, loose, relativize};
use crate::ui::tui::theme::fixed;

// The whole exchange: either the model roster (`list: true`), or one line per child with its cwd and variables.
pub(crate) fn block(args: &Args<'_>, result: Option<ToolOutcome<'_>>, cwd: &str) -> Vec<Row> {
    if args.flag("list") == Some(true) {
        let mut runs = head(State::of(result), "task");
        runs.push(Run::fixed(": list", fixed::MUTED));
        let mut out = vec![Row::line(runs)];
        let errors = error_under(result);
        if !errors.is_empty() {
            out.extend(errors);
            return out;
        }
        if let Some(outcome) = result {
            let lines: Vec<&str> = outcome
                .text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect();
            let total = lines.len();
            for (index, line) in lines.into_iter().enumerate() {
                let last = index + 1 == total;
                let runs = match line.split_once(" — ") {
                    Some((address, name)) => vec![
                        Run::plain(address),
                        tree::value(" — "),
                        Run::fixed(name, fixed::MUTED),
                    ],
                    None => vec![Run::plain(line)],
                };
                out.push(tree::entry(last, runs));
            }
        }
        return out;
    }
    let tasks = args.items("tasks");
    if tasks.is_empty() {
        let mut out = vec![Row::line(head(State::of(result), "task"))];
        out.extend(error_under(result));
        return out;
    }
    let mut out = Vec::new();
    for (index, item) in tasks.iter().enumerate() {
        let raw = item.str("template");
        let template = if raw.contains('/') {
            relativize(cwd, raw)
        } else {
            raw.to_string()
        };
        let mut text = format!(": template -> {template}");
        for (key, label) in [("model", "model"), ("maxToolCalls", "toolbudget")] {
            if let Some(value) = item.scalar(key) {
                text.push_str(&format!(", {label} {value}"));
            }
        }
        let mut runs = head(State::of_item(result, index), "task");
        runs.push(Run::fixed(text, fixed::MUTED));
        out.push(Row::line(runs));
        out.extend(children(item, cwd));
        out.extend(item_error(result, index));
    }
    out
}

fn children(item: &Value, cwd: &str) -> Vec<Row> {
    let landed = item.opt_str("cwd").filter(|path| !path.trim().is_empty());
    let vars: Vec<(String, String)> = match item.get("vars").map(loose) {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(k, v)| (k.clone(), v.as_scalar().unwrap_or_default()))
            .collect(),
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    if let Some(path) = landed {
        out.push(tree::entry(
            vars.is_empty(),
            vec![Run::plain("cwd "), tree::value(relativize(cwd, path))],
        ));
    }
    if !vars.is_empty() {
        out.push(tree::entry(true, vec![Run::plain("vars")]));
        for (key, value) in vars {
            out.push(tree::child(
                true,
                vec![Run::plain(format!("{key}={value}"))],
            ));
        }
    }
    out
}
