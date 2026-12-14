// alias: one line per call, and a tree for `list`.

use super::super::super::Val;
use super::super::super::row::{Row, Run};
use super::tree;
use super::{Args, State, ToolOutcome, error_under, head, item_error};
use crate::ui::tui::theme::fixed;

// The whole exchange: one line per alias, or a tree of names.
pub(crate) fn block(args: &Args<'_>, result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let state = State::of(result);
    let mut out = Vec::new();
    match args.op().as_str() {
        "add" | "del" => {
            let add = args.op() == "add";
            let items = args.items(if add { "aliases" } else { "names" });
            if items.is_empty() {
                out.push(Row::line(head(state, "Alias")));
            }
            for (index, item) in items.iter().enumerate() {
                let mut runs = head(State::of_item(result, index), "Alias");
                let text = if add {
                    format!(": {} => {}", item.str("name"), item.str("command"))
                } else {
                    format!(": del {}", item.as_str().unwrap_or_default())
                };
                runs.push(Run::fixed(text, fixed::MUTED));
                out.push(Row::line(runs));
                out.extend(item_error(result, index));
            }
        }
        _ => {
            out.push(Row::line(head(state, "Alias")));
            out.extend(list(result));
            out.extend(error_under(result));
        }
    }
    out
}

fn list(result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let entries = result.map_or(&[][..], |o| o.details_arr());
    let pairs: Vec<(String, String)> = if entries.is_empty() {
        result
            .map(|o| {
                o.text
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .map(|line| (line.to_string(), String::new()))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        entries
            .iter()
            .map(|entry| {
                (
                    entry.str("name").to_string(),
                    entry.str("command").to_string(),
                )
            })
            .collect()
    };
    let total = pairs.len();
    pairs
        .into_iter()
        .enumerate()
        .map(|(at, (name, command))| {
            let mut runs = vec![Run::plain(name)];
            if !command.is_empty() {
                runs.push(tree::value(" => "));
                runs.push(Run::plain(command));
            }
            tree::entry(at + 1 == total, runs)
        })
        .collect()
}
