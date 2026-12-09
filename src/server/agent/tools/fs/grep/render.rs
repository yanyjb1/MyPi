// The answer: the relation's own sections, the items, and the stamps.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use crate::server::agent::tools::contract::env::{GrepLimits, Seen};
use serde_json::{Value, json};

use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::{self, Relation, Source, SymbolIndex};
use crate::server::agent::tools::fs::mask;
use crate::server::agent::tools::fs::skeleton;
use crate::server::agent::tools::workspace::canonicalize_lenient;

use super::scan;

// The census's own room: its rows alone, the header and the relation block never charge it.
const LEDGER_MAX: usize = 500;

// One answered call's text, and the files whose lines it showed.
#[allow(clippy::too_many_arguments, clippy::similar_names)]
pub(crate) fn answer(
    query: &str,
    mode: &str,
    files: &[scan::File],
    zone: &scan::Zone,
    loader: &Loader,
    caps: GrepLimits,
    lavish: bool,
    misses: &[String],
    scope: &[String],
) -> (String, BTreeSet<usize>, Value) {
    let hits: usize = files
        .iter()
        .flat_map(|file| &file.items)
        .map(|item| item.hits.len())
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
    // Lavish raises the whole answer one tier: no front, no mixture of two densities.
    let tier = if lavish { counted.max(2) - 1 } else { counted };
    let mut out = format!(
        "grep \"{query}\": {}, {}, {}, {mode}, tier {tier}\n",
        view::plural(hits, "hit"),
        view::plural(items, "item"),
        view::plural(touched, "file"),
    );
    if scope.is_empty() {
        let _ = writeln!(out, "==> . in ./");
    } else {
        let label = scope
            .iter()
            .map(|entry| {
                let named = Path::new(entry.trim());
                let joined = if named.is_absolute() {
                    named.to_path_buf()
                } else {
                    zone.roots[0].join(named)
                };
                let root = scan::base(zone, &canonicalize_lenient(&joined));
                if root == zone.roots[0] {
                    format!("{entry} in ./")
                } else {
                    format!("{} in {}", entry, root.display())
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            out,
            "==> {}, {} used: {label}",
            view::plural(scope.len(), "path"),
            scope.len() - misses.len()
        );
    }

    let mut shown: BTreeSet<usize> = BTreeSet::new();

    // Every source line this answer printed, per file: a stain rides only where its own line stands.
    let mut drawn: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();

    // The three sections ask each language's own relation index, over the files that language owns: a workspace mixing Rust, Python and the web answers all of them, never the first one alone.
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
        // One language alone keeps its own way of saying nothing was found; several together only speak when one of them has something to show.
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
    let tail = footer(tier, lavish, omitted, misses);
    if !tail.is_empty() {
        out.push('\n');
        out.push_str(&tail);
    }
    let stained = stains(files, &drawn);
    (out, shown, stained)
}

// The relations of each language this batch holds, with the indices of the files that language owns. One entry per language that names a relation index, in the languages' own order.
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

// What the answer did not give, then the one move that would give more of it.
fn footer(tier: usize, lavish: bool, omitted: usize, misses: &[String]) -> String {
    let mut out = String::new();
    if tier > 1 {
        let hint = match (tier, lavish) {
            (3, true) => {
                "DOWNSHIFTED: narrow down the `scope`, or call `read` with `path: \"<file>:!item\"` and `start` set to an item header you care about.\n"
            }
            (3, false) => {
                "DOWNSHIFTED: set `lavish` true to raise the answer tier, narrow down the `scope`, or call `read` with `path: \"<file>:!item\"` and `start` set to an item header you care about.\n"
            }
            (_, true) => "DOWNSHIFTED: narrow down the `scope`.\n",
            (_, false) => {
                "DOWNSHIFTED: set `lavish` true to raise the answer tier, or narrow down the `scope`.\n"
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

// A relation's rows as one block: each heading, then its lines, in the language's own order.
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

// Every line this answer drew, stained by each file's own language: the header, the relations, the census and the footer print no line of a file.
fn stains(files: &[scan::File], drawn: &BTreeMap<usize, BTreeSet<usize>>) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for (at, lines) in drawn {
        let file = &files[*at];
        let spans: Vec<lang::Stained> = lang::stains(&file.path, &file.text)
            .into_iter()
            .filter(|one| lines.contains(&one.line.saturating_sub(1)))
            .collect();
        if !spans.is_empty() {
            out.push(
                json!({ "path": file.path.display().to_string(), "spans": lang::spans(&spans) }),
            );
        }
    }
    Value::Array(out)
}

// The hits at tier 1 or 2: whole items, then outlines.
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
        // Masked before drawing, never in the stamp: a base64 image payload would otherwise ride into a tier-1 answer whole.
        let raw = mask::block(&file.text.lines().collect::<Vec<_>>());
        let width = skeleton::width(raw.len());
        let label = view::rel(scan::base(zone, &file.path), &file.path);
        let mut lines = drawn_lines(file, tier);
        // A folded run draws its first line alone, so the lines it spent carry no stain.
        lines.retain(|at| matches!(raw.get(*at), Some(mask::Shown::Line(_))));
        let block = if tier == 1 {
            whole(file, &raw, width, &label)
        } else {
            outline(file, &raw, width, &label)
        };
        out.push_str(&block);
        shown.insert(at);
        drawn.insert(at, lines);
    }
}

// The 0-based lines one file's block stands for: every line of an item at tier 1; its ancestors' heads and its key and hit lines below.
fn drawn_lines(file: &scan::File, tier: usize) -> BTreeSet<usize> {
    let mut lines: BTreeSet<usize> = BTreeSet::new();
    for item in &file.items {
        if tier == 1 {
            lines.extend(item.open..=item.close);
        } else {
            lines.extend(file.table.around(item.open).iter().map(|(at, _)| *at));
            lines.extend(
                (item.open..=item.close)
                    .filter(|index| item.hits.contains(index) || file.table.key(*index)),
            );
        }
    }
    lines
}

// Tier 1: every line of every item; only key lines and hit lines carry a number.
fn whole(file: &scan::File, raw: &[mask::Shown<'_>], width: usize, label: &str) -> String {
    let mut out = String::new();
    for item in &file.items {
        let _ = writeln!(out, "{label}:{}", item.open + 1);
        let above: Vec<String> = file
            .table
            .around(item.open)
            .iter()
            .filter(|(at, _)| *at != item.open)
            .filter_map(|(at, piece)| {
                let exact = piece.exact.as_deref()?;
                let close = piece.mate.unwrap_or(*at) + 1;
                Some(format!("{exact} ({}..{close})", at + 1))
            })
            .collect();
        if !above.is_empty() {
            let _ = writeln!(out, "  in: {}", above.join(" > "));
        }
        for index in item.open..=item.close {
            let Some(mask::Shown::Line(text)) = raw.get(index) else {
                continue;
            };
            let mark = (item.hits.contains(&index) || file.table.key(index)).then_some(index + 1);
            out.push_str(&skeleton::numbered(width, mark, text.as_ref()));
            out.push('\n');
        }
    }
    out
}

// Tier 2: the outline of every item — its ancestors' head lines once per file, then its key lines and hit lines, the item's own head row carrying where the piece closes.
fn outline(file: &scan::File, raw: &[mask::Shown<'_>], width: usize, label: &str) -> String {
    let mut out = format!("{label}\n");
    let mut heads: BTreeSet<usize> = BTreeSet::new();
    for item in &file.items {
        for (at, _) in file.table.around(item.open) {
            if at != item.open && heads.insert(at) {
                if let Some(mask::Shown::Line(text)) = raw.get(at) {
                    out.push_str(&skeleton::numbered(width, Some(at + 1), text.as_ref()));
                    out.push('\n');
                }
                out.push('\n');
            }
        }
        for index in item.open..=item.close {
            if !file.table.key(index) && !item.hits.contains(&index) {
                continue;
            }
            let Some(mask::Shown::Line(text)) = raw.get(index) else {
                continue;
            };
            out.push_str(&skeleton::numbered(width, Some(index + 1), text.as_ref()));
            out.push('\n');
        }
    }
    out
}

// Tier 3: per-file summary (widest first) with each hit line and its enclosing item header (for open/close blocks), within the row room.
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
        let raw = mask::block(&file.text.lines().collect::<Vec<_>>());
        let width = skeleton::width(raw.len());
        let mut lines: BTreeSet<usize> = BTreeSet::new();
        for item in &file.items {
            if used >= room {
                break;
            }
            // Only emit the enclosing item header when the item is an open/close block.
            let has_envelope = item.open < item.close
                || file
                    .table
                    .line(item.open)
                    .is_some_and(|line| line.mate.is_some());
            if has_envelope
                && !item.hits.contains(&item.open)
                && let Some(mask::Shown::Line(text)) = raw.get(item.open)
            {
                out.push_str(&skeleton::numbered(
                    width,
                    Some(item.open + 1),
                    text.as_ref(),
                ));
                out.push('\n');
                lines.insert(item.open);
                used += 1;
            }
            for &hit in &item.hits {
                if used >= room {
                    break;
                }
                let Some(mask::Shown::Line(text)) = raw.get(hit) else {
                    continue;
                };
                out.push_str(&skeleton::numbered(width, Some(hit + 1), text.as_ref()));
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

// One answered call's stamp: the files whose lines an answer showed, into `seen`.
pub(crate) fn stamp(seen: &mut Seen, files: &[scan::File], shown: &BTreeSet<usize>) {
    for at in shown {
        let file = &files[*at];
        seen.stamp(file.path.clone(), &file.text);
    }
}
