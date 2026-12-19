// Tool answers and front-end diff memos for a batch's file transaction.

use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use super::audit::{self, Slot};
use super::item;
use super::lang::{self, Table, verdict::Outcome};
use super::skeleton::{self, Doc, fold, mask};
use super::text;
use super::transaction::edit::{Patch, Why};
use super::transaction::{Asked, Change, Foreign, Kind, drain, reason};
use crate::server::agent::request::contract::ItemOk;
use crate::server::agent::tools::contract::call::INTERRUPTED;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::spec::Args;

// One finished call's answer, kept for its own turn in the batch.
#[derive(Debug, Clone)]
pub(crate) struct Answer {
    pub(crate) text: String,
    pub(crate) memo: Option<Value>,
    // One outcome for the whole file: a single failed range makes it failed.
    pub(crate) items: Vec<ItemOk>,
    // Why the call was refused before any of its ranges could be read.
    pub(crate) refusal: Option<String>,
}

impl Answer {
    // What the front door hands the model.
    pub(crate) fn output(&self) -> ToolOutput {
        let mut out = match &self.memo {
            Some(memo) => ToolOutput::with_memo(self.text.clone(), memo.clone()),
            None => ToolOutput::text(self.text.clone()),
        };
        out.items = self.items.clone();
        if let Some(reason) = &self.refusal {
            out = out.failure(reason.clone());
        }
        out
    }
}

// Entry point shared by `write`, `splice`, and `edit`: drain the batch plan, answer siblings, return this call's output.
pub(crate) fn run(env: &mut Env, kind: Kind, args: &Args) -> Result<ToolOutput> {
    if let Some(answer) = env.run.plan.handed.get(&env.run.current).cloned() {
        return Ok(answer.output());
    }
    let raw = args.str(0)?;
    if kind == Kind::Write
        && let Some(parent) = env.workspace.resolve(&raw, false)?.parent()
    {
        anyhow::ensure!(
            parent.is_dir(),
            "parent directory does not exist: {} (create the directory first)",
            parent.display()
        );
    }

    let Some(asked) = env.run.plan.about(&env.run.current).cloned() else {
        return Ok(ToolOutput::text(failed_text(
            kind,
            &raw,
            "this call is no longer part of its batch",
        ))
        .failure(format!("this call is no longer part of its batch: {raw}")));
    };
    let Some(file) = asked.file else {
        let said = asked.why.clone().unwrap_or_default();
        return Ok(ToolOutput::text(failed_text(kind, &raw, &said)).failure(said));
    };

    match drain(env) {
        Some(Ok(())) => {}
        Some(Err(e)) => return Err(e),
        None => {
            return Ok(ToolOutput::text(format!(
                "{raw}: nothing was written, the turn was stopped"
            ))
            .failure(INTERRUPTED));
        }
    }

    let current = env.run.current.clone();
    let waiting: Vec<String> = env
        .run
        .batch
        .iter()
        .map(|call| call.call_id.clone())
        .filter(|call| *call != current)
        .collect();
    for call_id in waiting {
        if env.run.plan.handed.contains_key(&call_id) {
            continue;
        }
        let Some(answered) = env.run.plan.about(&call_id).cloned() else {
            continue;
        };
        let Some(at) = answered.file else {
            continue;
        };
        if env.run.plan.files[at].landed.is_none() {
            continue;
        }
        let answer = answer_one(env, &call_id, &answered, at);
        env.run.plan.handed.insert(call_id, answer);
    }

    Ok(answer_one(env, &current, &asked, file).output())
}

// Build one call's answer and register its audit shell for batch-end checking.
fn answer_one(env: &mut Env, call_id: &str, asked: &Asked, file: usize) -> Answer {
    let (answer, slots) = build(env, call_id, asked, file);
    let path = env.run.plan.files[file].path.clone();
    audit::push_shell(
        env,
        call_id,
        &path,
        asked.unfold,
        asked.kind == Kind::Write,
        slots,
    );
    answer
}

fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Write => "write",
        Kind::Splice => "splice",
        Kind::Edit => "edit",
    }
}

fn failed_text(kind: Kind, raw: &str, why: &str) -> String {
    format!(
        "{} {raw}: FAILED, NOTHING WRITTEN\n\n!ERROR: {why}",
        word(kind)
    )
}

fn build(env: &Env, call_id: &str, asked: &Asked, file: usize) -> (Answer, Vec<Slot>) {
    let held = &env.run.plan.files[file];
    let landed = held
        .landed
        .as_ref()
        .expect("a call is answered once its file has landed");
    let raw = rel(env, &held.path);
    if let Some(why) = &asked.why {
        return (
            Answer {
                text: failed_text(asked.kind, &raw, why),
                memo: None,
                items: vec![ItemOk::failed(why.clone())],
                refusal: Some(why.clone()),
            },
            Vec::new(),
        );
    }

    let mut text;
    let mut memo;
    let mut slots: Vec<Slot> = Vec::new();
    let mut failure: Option<String> = None;

    match asked.kind {
        Kind::Splice | Kind::Edit => {
            let lines: Vec<&str> = landed.shown.lines().collect();
            let base = text::lines_of(&landed.base);
            let table = lang::table(&held.path, &landed.shown);
            let base_table = lang::table(&held.path, &landed.base);
            let mut entries = Vec::new();
            for slice in &asked.items {
                if let Some(why) = &slice.why {
                    entries.push(Entry::Broken {
                        index: slice.index,
                        why,
                    });
                    slots.push(Slot {
                        landing: None,
                        insert_at: 0,
                    });
                    failure = Some(
                        "some edits were refused; the file is only partly written".to_string(),
                    );
                    continue;
                }
                for at in slice.from..slice.to {
                    let Change::Patch { patch, .. } = &held.changes[at] else {
                        continue;
                    };
                    let (before, after) = excerpt(patch, &base, &base_table);
                    let why = landed.why[at].as_ref();
                    entries.push(Entry::Patch {
                        patch,
                        at: landed.spots[at].unwrap_or((0, 0)),
                        why,
                        before,
                        after,
                    });
                    slots.push(Slot {
                        landing: if why.is_none() {
                            landed.spots[at]
                        } else {
                            None
                        },
                        insert_at: 0,
                    });
                }
            }
            let (body, drawn, marks) = render_sheet(
                word(asked.kind),
                &raw,
                &held.path,
                &landed.base,
                &base,
                &lines,
                &table,
                &mut entries,
            );
            text = body;
            memo = Some(drawn);
            if marks.is_empty() {
                let at = text.lines().count();
                for slot in &mut slots {
                    slot.insert_at = at;
                }
            } else {
                for (slot, mark) in slots.iter_mut().zip(marks) {
                    slot.insert_at = mark;
                }
            }
            if asked
                .items
                .iter()
                .any(|slice| (slice.from..slice.to).any(|at| landed.why[at].is_some()))
                || env
                    .run
                    .plan
                    .foreign
                    .get(call_id)
                    .is_some_and(|cuts| cuts.iter().any(|cut| cut.why.is_some()))
            {
                failure =
                    Some("some edits were refused; the file is only partly written".to_string());
            }
        }
        Kind::Write => {
            let at = asked.items.first().map_or(0, |slice| slice.from);
            let Change::Write { text: written } = &held.changes[at] else {
                unreachable!("a write call's own change is a write")
            };
            text = format!(
                "{} {} ({bytes} bytes)",
                if held.exists { "overwrote" } else { "created" },
                held.path.display(),
                bytes = landed.shown.len()
            );
            if env.defaults.lang_support
                && let Some(parse) = lang::parse(&held.path)
            {
                match parse(written, &held.path, &env.stop) {
                    Outcome::Parsed | Outcome::Stopped => {}
                    Outcome::Unparsed(why) => {
                        let said = audit::unparsed(&why);
                        text.push('\n');
                        text.push_str(&said);
                        failure = Some(said);
                    }
                    Outcome::Skipped(why) => {
                        text.push_str("\n!WARN ");
                        text.push_str(&why);
                    }
                }
            }
            memo = lang::code_memo(&held.path, written)
                .and_then(|painted| serde_json::from_str(&painted).ok());
            if let Some(why) = landed.why[at].as_ref() {
                let said = reason(why);
                text = failed_text(asked.kind, &raw, &said);
                memo = None;
                failure = Some(said);
            } else {
                slots.push(Slot {
                    landing: None,
                    insert_at: text.lines().count(),
                });
            }
        }
    }

    for cut in env.run.plan.foreign.get(call_id).into_iter().flatten() {
        text.push('\n');
        text.push_str(&foreign_block(env, cut));
    }

    (
        Answer {
            text,
            memo,
            items: vec![match failure {
                Some(why) => ItemOk::failed(why),
                None => ItemOk::ok(),
            }],
            refusal: None,
        },
        slots,
    )
}

enum Entry<'a> {
    Broken {
        index: usize,
        why: &'a str,
    },
    Patch {
        patch: &'a Patch,
        at: (usize, usize),
        why: Option<&'a Why>,
        before: Vec<(usize, String)>,
        after: Vec<(usize, String)>,
    },
}

impl Entry<'_> {
    fn from_line(&self) -> usize {
        match self {
            Entry::Broken { .. } => 0,
            Entry::Patch { patch, .. } => patch.from_line,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_sheet(
    tool: &str,
    path: &str,
    real: &Path,
    base_text: &str,
    base: &[String],
    lines: &[&str],
    table: &Table,
    entries: &mut [Entry<'_>],
) -> (String, Value, Vec<usize>) {
    let width = skeleton::width(lines.len());
    let applied = entries
        .iter()
        .filter(|e| matches!(e, Entry::Patch { why: None, .. }))
        .count();
    let verdict = if applied == 0 {
        "FAILED, NOTHING WRITTEN"
    } else if applied < entries.len() {
        "PARTLY FAILED"
    } else {
        "OK"
    };
    let head = format!("{tool} {path}: {verdict}");
    if applied == entries.len() && !entries.is_empty() {
        return (
            head,
            memo(entries, real, base_text, base, lines),
            Vec::new(),
        );
    }
    let mut out = vec![head];
    let mut marks = Vec::with_capacity(entries.len());
    for entry in entries.iter() {
        out.push(String::new());
        match entry {
            Entry::Broken { why, .. } => out.push(format!("!ERROR: {why}")),
            Entry::Patch { patch, at, why, .. } => match why {
                None => {
                    let (first, last) = *at;
                    out.push(format!("{path}:{}", text::span(first, last)));
                    if !patch.cut
                        && let Some(crumb) = item::breadcrumb(table, first.saturating_sub(1), 2)
                    {
                        out.push(format!("  in: {crumb}"));
                    }
                    let new_lines = text::take_lines(lines, first, last);
                    let (shown, sign) = if new_lines.is_empty() {
                        (patch.taken(base), '-')
                    } else {
                        (new_lines.as_slice(), '+')
                    };
                    out.extend(fold::diff_side(shown, first, sign, width));
                }
                Some(Why::Overlap) => out.push("!ERROR: OVERLAP".to_string()),
                Some(Why::Mismatch(error)) => {
                    let sent = (patch.from_line, patch.to_line);
                    let moved = if sent == *at {
                        ""
                    } else {
                        "SHIFTED, these lines are now "
                    };
                    out.push(format!(
                        "{moved}{}; REREAD OR REGREP to issue another splice",
                        text::span(at.0, at.1)
                    ));
                    out.push(format!("!ERROR: {error}"));
                }
                Some(Why::Unparsed(error)) => {
                    out.push(format!(
                        "{}; syntax gate rejected this edit, left out",
                        text::span(patch.from_line, patch.to_line)
                    ));
                    out.push(format!("!ERROR: {error}"));
                }
                Some(Why::Shadowed(error)) => {
                    out.push(format!(
                        "{}; nothing of this file landed",
                        text::span(patch.from_line, patch.to_line)
                    ));
                    out.push(format!("!ERROR: {error}"));
                }
            },
        }
        marks.push(out.len());
    }
    (
        out.join("\n"),
        memo(entries, real, base_text, base, lines),
        marks,
    )
}

fn memo(
    entries: &mut [Entry<'_>],
    real: &Path,
    base_text: &str,
    base: &[String],
    lines: &[&str],
) -> Value {
    let stains = lang::stains(real, base_text);
    trim_excerpts(entries);
    let segments: Vec<Value> = entries
        .iter()
        .map(|entry| match entry {
            Entry::Broken { index, why } => json!({
                "edit": index,
                "state": "rejected",
                "fromLine": 0,
                "atLine": 0,
                "old": [],
                "new": [],
                "error": why,
                "before": Value::Null,
                "after": Value::Null,
                "spans": [],
            }),
            Entry::Patch {
                patch,
                at,
                why,
                before,
                after,
            } => {
                let from = patch.from_line;
                let place = match why {
                    None | Some(Why::Mismatch(_)) => at.0,
                    _ => from,
                };
                let new_owned = if why.is_none() {
                    text::take_lines(lines, at.0, at.1)
                } else {
                    patch.new_lines.clone()
                };
                let span_lines: Vec<usize> =
                    before.iter().chain(after.iter()).map(|(n, _)| *n).collect();
                let spans: Vec<Value> = stains
                    .iter()
                    .filter(|one| span_lines.contains(&one.line))
                    .map(lang::Stained::json)
                    .collect();
                json!({
                    "edit": patch.index,
                    "state": if why.is_none() { "applied" } else { "rejected" },
                    "fromLine": from,
                    "atLine": place,
                    "old": masked(from, patch.taken(base)),
                    "new": masked(place, &new_owned),
                    "error": why.map(reason),
                    "before": run_json(before),
                    "after": run_json(after),
                    "spans": spans,
                })
            }
        })
        .collect();
    json!({ "segments": segments })
}

// Deduplicate overlapping excerpt lines across edits in file order.
fn trim_excerpts(entries: &mut [Entry<'_>]) {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|at| entries[*at].from_line());
    let mut shown = 0usize;
    for place in 0..order.len() {
        let idx = order[place];
        let below = order.get(place + 1).map_or(usize::MAX, |next| {
            entries[*next].from_line().saturating_sub(1)
        });
        let Entry::Patch {
            patch,
            before,
            after,
            ..
        } = &mut entries[idx]
        else {
            continue;
        };
        let opens = patch.from_line;
        before.retain(|(n, _)| *n > shown && *n <= opens.saturating_sub(1));
        shown = shown.max(patch.to_line);
        after.retain(|(n, _)| *n > shown && *n <= below);
        if let Some((last, _)) = after.last() {
            shown = shown.max(*last);
        }
    }
}

fn run_json(lines: &[(usize, String)]) -> Value {
    if lines.is_empty() {
        return Value::Null;
    }
    json!({
        "lines": lines.iter().map(|(at, text)| json!([at, mask::line(text)])).collect::<Vec<_>>(),
    })
}

fn masked(first: usize, lines: &[String]) -> Vec<(usize, String)> {
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    mask::block(&refs)
        .into_iter()
        .enumerate()
        .filter_map(|(back, held)| match held {
            mask::Shown::Line(text) => Some((first + back, text.into_owned())),
            mask::Shown::Skip => None,
        })
        .collect()
}

// The outermost item around one patch frames it with skeleton lines only.
fn excerpt(
    patch: &Patch,
    base: &[String],
    table: &Table,
) -> (Vec<(usize, String)>, Vec<(usize, String)>) {
    let Some(outer) = item::outermost(table, patch.from_line.saturating_sub(1)) else {
        return (Vec::new(), Vec::new());
    };
    let before = Doc::skeleton_run(
        base,
        table,
        outer.first(),
        patch.from_line.saturating_sub(1),
    );
    let after = Doc::skeleton_run(base, table, patch.to_line + 1, outer.last());
    (before, after)
}

fn foreign_block(env: &Env, cut: &Foreign) -> String {
    let where_from = rel(env, &cut.path);
    let mut out = format!("{where_from}:{}", text::span(cut.first, cut.last));
    match &cut.why {
        None => {
            for line in &cut.taken {
                out.push_str(&format!("\n- {line}"));
            }
        }
        Some(why) => out.push_str(&format!(
            "\n  the cut from {where_from} did not land: {why}; its lines stayed where they were, so the macro only copied them"
        )),
    }
    out
}

fn rel(env: &Env, path: &Path) -> String {
    let cwd = env.workspace.cwd();
    match path.strip_prefix(&cwd) {
        Ok(rest) => rest.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}
