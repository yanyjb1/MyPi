// The answer: the relation's own sections, the items, and the stamps.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde_json::Value;

use super::scan;
use crate::server::agent::tools::contract::env::GrepLimits;
use crate::server::agent::tools::fs::item;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::{Relation, Source, SymbolIndex};
use crate::server::agent::tools::fs::license::Seen;
use crate::server::agent::tools::fs::skeleton::{self, Doc};

// The census's own room: its rows alone, the header and the relation block never charge it.
const LEDGER_MAX: usize = 500;

#[allow(clippy::too_many_arguments, clippy::similar_names)]
pub(crate) fn answer(
    query: &str,
    mode: &str,
    files: &[scan::File],
    zone: &scan::Zone,
    loader: &Loader,
    caps: GrepLimits,
    lavish: bool,
    scope: &scan::Scope,
) -> (String, BTreeSet<usize>, Value) {
    let hits: usize = files
        .iter()
        .flat_map(|file| &file.items)
        .map(|one| one.hits.len())
        .sum();
    let items: usize = files.iter().map(|file| file.items.len()).sum();
    let touched = files.iter().filter(|file| !file.items.is_empty()).count();
    let counted: usize = if items <= caps.deep {
        1
    } else if items <= caps.fold {
        2
    } else {
        3
    };
    let tier = if lavish { counted.max(2) - 1 } else { counted };
    let mut out = format!(
        "grep \"{query}\": {}, {}, {}, {mode}, tier {tier}\n",
        view::plural(hits, "hit"),
        view::plural(items, "item"),
        view::plural(touched, "file"),
    );
    if !scope.named {
        let _ = writeln!(out, "==> . in ./");
    } else {
        let label = scope_label(zone, &scope.picked);
        let named = scope.picked.len() + scope.misses.len();
        if label.is_empty() {
            let _ = writeln!(out, "==> {}, 0 used", view::plural(named, "path"));
        } else {
            let _ = writeln!(
                out,
                "==> {}, {} used: {label}",
                view::plural(named, "path"),
                scope.picked.len()
            );
        }
    }

    let mut shown: BTreeSet<usize> = BTreeSet::new();
    let mut drawn: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();

    let groups = groups(files);
    let many = groups.len() > 1;
    for (relations, members) in groups {
        let sources: Vec<Source> = members
            .iter()
            .map(|at| Source {
                path: &files[*at].path,
                text: &files[*at].text,
                table: &files[*at].table,
            })
            .collect();
        let relation = (relations.scan)(
            &sources,
            scan::base(zone, &files[members[0]].path),
            query,
            loader,
        );
        if many && relation.used.is_empty() {
            continue;
        }
        for &index in &relation.used {
            if let Some(at) = members.get(index) {
                shown.insert(*at);
            }
        }
        let block = paint(&relation);
        if !block.is_empty() {
            out.push('\n');
            out.push_str(&block);
        }
    }
    out.push('\n');
    let omitted = if tier == 3 {
        let (rows, more) = census(files, zone, &mut shown, &mut drawn, LEDGER_MAX);
        out.push_str(&rows);
        more
    } else {
        draw(files, zone, tier, &mut out, &mut shown, &mut drawn);
        0
    };
    let tail = footer(tier, lavish, omitted, &scope.misses);
    if !tail.is_empty() {
        out.push('\n');
        out.push_str(&tail);
    }
    let stained = stains(files, &drawn);
    (out, shown, stained)
}

fn scope_label(zone: &scan::Zone, picked: &[scan::Picked]) -> String {
    let mut grouped: Vec<(&std::path::Path, Vec<&str>)> = Vec::new();
    for one in picked {
        let root = scan::base(zone, &one.base);
        match grouped.iter_mut().find(|(held, _)| *held == root) {
            Some((_, names)) => names.push(&one.raw),
            None => grouped.push((root, vec![&one.raw])),
        }
    }
    grouped
        .into_iter()
        .map(|(root, names)| {
            let joined = names.join(", ");
            if root == zone.roots[0] {
                format!("{joined} in ./")
            } else {
                format!("{joined} in {}", root.display())
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn groups(files: &[scan::File]) -> Vec<(&'static SymbolIndex, Vec<usize>)> {
    let mut out: Vec<(&'static SymbolIndex, Vec<usize>)> = Vec::new();
    for (at, file) in files.iter().enumerate() {
        let Some(relations) = file.table.language().and_then(|one| one.symbols) else {
            continue;
        };
        match out
            .iter_mut()
            .find(|(held, _)| std::ptr::eq(*held, relations))
        {
            Some((_, members)) => members.push(at),
            None => out.push((relations, vec![at])),
        }
    }
    out
}

fn footer(tier: usize, lavish: bool, omitted: usize, misses: &[String]) -> String {
    let mut out = String::new();
    if tier > 1 {
        let hint = match (tier, lavish) {
            (3, true) => {
                "DOWNSHIFTED (tier 3, many matching items): narrow `scope`, or call `read` with `path: \"<file>:!item\"` and `start` set to an item header to inspect full blocks.\n"
            }
            (3, false) => {
                "DOWNSHIFTED (tier 3, many matching items): set `lavish: true` to raise detail to tier 2, narrow `scope`, or call `read` with `path: \"<file>:!item\"` and `start` set to an item header.\n"
            }
            (_, true) => {
                "DOWNSHIFTED (tier 2, outlined items): narrow `scope` for full tier 1 blocks, or call `read` with `path: \"<file>:!item\"` on a specific header.\n"
            }
            (_, false) => {
                "DOWNSHIFTED (tier 2, outlined items): set `lavish: true` to expand full tier 1 blocks, or narrow `scope`.\n"
            }
        };
        out.push_str(hint);
    }
    if omitted > 0 {
        let _ = writeln!(out, "[+{omitted} more files]");
    }
    for miss in misses {
        out.push_str(miss);
        out.push('\n');
    }
    out
}

fn paint(relation: &Relation) -> String {
    let mut out = String::new();
    for row in &relation.rows {
        match &row.heading {
            Some(heading) => out.push_str(heading),
            None => out.push_str(&row.text),
        }
        out.push('\n');
    }
    out
}

fn stains(files: &[scan::File], drawn: &BTreeMap<usize, BTreeSet<usize>>) -> Value {
    let out: Vec<Value> = drawn
        .iter()
        .filter_map(|(at, lines)| {
            let file = &files[*at];
            skeleton::stains_entry(&file.path, &file.text, |line| {
                lines.contains(&line.saturating_sub(1))
            })
        })
        .collect();
    Value::Array(out)
}

fn draw(
    files: &[scan::File],
    zone: &scan::Zone,
    tier: usize,
    out: &mut String,
    shown: &mut BTreeSet<usize>,
    drawn: &mut BTreeMap<usize, BTreeSet<usize>>,
) {
    for (at, file) in files.iter().enumerate() {
        if file.items.is_empty() {
            continue;
        }
        let doc = Doc::new(&file.path, &file.text);
        let label = view::rel(scan::base(zone, &file.path), &file.path);
        let mut lines = drawn_lines(file, tier);
        lines.retain(|at| doc.visible(*at));
        let block = if tier == 1 {
            whole(file, &doc, &label)
        } else {
            outline(file, &doc, &label)
        };
        out.push_str(&block);
        shown.insert(at);
        drawn.insert(at, lines);
    }
}

fn drawn_lines(file: &scan::File, tier: usize) -> BTreeSet<usize> {
    let mut lines: BTreeSet<usize> = BTreeSet::new();
    for one in &file.items {
        if tier == 1 {
            lines.extend(one.item.open..=one.item.close);
        } else {
            lines.extend(file.table.around(one.item.open).iter().map(|(at, _)| *at));
            lines.extend(
                (one.item.open..=one.item.close)
                    .filter(|index| one.hits.contains(index) || file.table.key(*index)),
            );
        }
    }
    lines
}

// Tier 1: every line of every item; only key lines and hit lines carry a number.
fn whole(file: &scan::File, doc: &Doc<'_>, label: &str) -> String {
    let mut out = String::new();
    for one in &file.items {
        let _ = writeln!(out, "{label}:{}", one.item.first());
        let above = item::ancestor_labels(&file.table, one.item.open);
        if !above.is_empty() {
            let _ = writeln!(out, "  in: {}", above.join(" > "));
        }
        for index in one.item.open..=one.item.close {
            let Some(text) = doc.line(index) else {
                continue;
            };
            let mark = (one.hits.contains(&index) || file.table.key(index)).then_some(index + 1);
            out.push_str(&skeleton::numbered(doc.width, mark, text));
            out.push('\n');
        }
    }
    out
}

// Tier 2: the outline of every item — its ancestors' head lines once per file, then its key lines and hit lines.
fn outline(file: &scan::File, doc: &Doc<'_>, label: &str) -> String {
    let mut out = format!("{label}\n");
    let mut heads: BTreeSet<usize> = BTreeSet::new();
    for one in &file.items {
        for (at, _) in file.table.around(one.item.open) {
            if at != one.item.open && heads.insert(at) {
                if let Some(text) = doc.line(at) {
                    out.push_str(&skeleton::numbered(doc.width, Some(at + 1), text));
                    out.push('\n');
                }
                out.push('\n');
            }
        }
        for index in one.item.open..=one.item.close {
            if !file.table.key(index) && !one.hits.contains(&index) {
                continue;
            }
            let Some(text) = doc.line(index) else {
                continue;
            };
            out.push_str(&skeleton::numbered(doc.width, Some(index + 1), text));
            out.push('\n');
        }
    }
    out
}

// Tier 3: per-file summary (widest first) with each hit line and its enclosing item header (for open/close blocks).
fn census(
    files: &[scan::File],
    zone: &scan::Zone,
    shown: &mut BTreeSet<usize>,
    drawn: &mut BTreeMap<usize, BTreeSet<usize>>,
    room: usize,
) -> (String, usize) {
    let mut rows: Vec<(usize, String, usize)> = files
        .iter()
        .enumerate()
        .filter(|(_, file)| !file.items.is_empty())
        .map(|(at, file)| {
            let root = scan::base(zone, &file.path);
            (at, view::rel(root, &file.path), file.items.len())
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.2));
    let total = rows.len();
    let mut out = String::new();
    let mut used = 0usize;
    let mut listed = 0usize;
    for (at, path, count) in rows {
        if used >= room {
            break;
        }
        let _ = writeln!(out, "  {path}  {}", view::plural(count, "item"));
        used += 1;
        listed += 1;
        shown.insert(at);

        let file = &files[at];
        let doc = Doc::new(&file.path, &file.text);
        let mut lines: BTreeSet<usize> = BTreeSet::new();
        for one in &file.items {
            if used >= room {
                break;
            }
            if one.item.enveloped
                && !one.hits.contains(&one.item.open)
                && let Some(text) = doc.line(one.item.open)
            {
                out.push_str(&skeleton::numbered(doc.width, Some(one.item.first()), text));
                out.push('\n');
                lines.insert(one.item.open);
                used += 1;
            }
            for &hit in &one.hits {
                if used >= room {
                    break;
                }
                let Some(text) = doc.line(hit) else {
                    continue;
                };
                out.push_str(&skeleton::numbered(doc.width, Some(hit + 1), text));
                out.push('\n');
                lines.insert(hit);
                used += 1;
            }
        }
        if !lines.is_empty() {
            drawn.insert(at, lines);
        }
    }
    (out, total.saturating_sub(listed))
}

pub(crate) fn stamp(seen: &mut Seen, files: &[scan::File], shown: &BTreeSet<usize>) {
    for at in shown {
        let file = &files[*at];
        seen.stamp(file.path.clone(), &file.text);
    }
}
