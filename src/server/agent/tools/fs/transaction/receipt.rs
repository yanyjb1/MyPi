// What the model reads back for a `splice`: the verdict, then one block per edit — `path:first-last`, the enclosing item breadcrumb, and numbered +/- diff lines.

use serde_json::{Value, json};

use super::edit::{Patch, Why};
use crate::server::agent::tools::fs::item;
use crate::server::agent::tools::fs::lang::{self, Table};
use crate::server::agent::tools::fs::skeleton::{self, Doc, fold, mask};
use crate::server::agent::tools::fs::text;

// What one side of the excerpt holds: its lines, each with the file line it stands on, 1-based.
#[derive(Default)]
pub(crate) struct Run {
    pub lines: Vec<(usize, String)>,
}

// The lines around one edit, taken from the file as it stood before the write.
#[derive(Default)]
pub(crate) struct Context {
    pub before: Option<Run>,
    pub after: Option<Run>,
}

// One edit of one call, as that call's answer shows it and as a front end draws it.
pub(crate) struct Row {
    pub index: usize,
    pub from: usize,
    pub state: State,
    pub old: Vec<String>,
    pub new: Vec<String>,
    pub error: Option<String>,
    pub context: Context,
}

impl Row {
    // An item the call could not read at all: no range, no lines.
    pub(crate) fn broken(index: usize, why: String) -> Row {
        Row {
            index,
            from: 0,
            state: State::Broken,
            old: Vec::new(),
            new: Vec::new(),
            error: Some(why),
            context: Context::default(),
        }
    }
}

pub(crate) enum State {
    Applied {
        first: usize,
        last: usize,
        // The item holding it, innermost two, outermost first: `impl X for Y > fn z`.
        item: Option<String>,
    },
    Overlap,
    Mismatch {
        sent: (usize, usize),
        now: (usize, usize),
    },
    Unparsed {
        sent: (usize, usize),
        why: String,
    },
    Refused {
        sent: (usize, usize),
        why: String,
    },
    Broken,
}

// The answer's fixed points: the tool name, the file it writes, and how many lines it holds now.
pub(crate) struct Sheet<'a> {
    pub tool: &'static str,
    pub path: &'a str,
    pub lines: usize,
    pub real: &'a std::path::Path,
    pub base: &'a str,
}

// The answer's text, the memo a front end draws from, and where each edit's audit lines hang.
pub(crate) fn build(sheet: &Sheet<'_>, rows: &[Row]) -> (String, Value, Vec<usize>) {
    let path = sheet.path;
    let width = skeleton::width(sheet.lines);
    let landed = rows
        .iter()
        .filter(|row| matches!(row.state, State::Applied { .. }))
        .count();

    let head = head(sheet.tool, path, landed, rows.len());
    if landed == rows.len() && !rows.is_empty() {
        return (head, memo(rows, sheet), Vec::new());
    }
    let mut out = vec![head];
    let mut marks = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(String::new());
        match &row.state {
            State::Applied { first, last, item } => {
                out.push(format!("{path}:{}", text::span(*first, *last)));
                if let Some(item) = item {
                    out.push(format!("  in: {item}"));
                }
                let (lines, sign) = if row.new.is_empty() {
                    (&row.old, '-')
                } else {
                    (&row.new, '+')
                };
                out.extend(fold::diff_side(lines, *first, sign, width));
            }
            State::Overlap => out.push("!ERROR: OVERLAP".to_string()),
            State::Mismatch { sent, now } => {
                let moved = if sent == now {
                    ""
                } else {
                    "SHIFTED, these lines are now "
                };
                out.push(format!(
                    "{moved}{}; REREAD OR REGREP to issue another splice",
                    text::span(now.0, now.1)
                ));
                if let Some(error) = &row.error {
                    out.push(format!("!ERROR: {error}"));
                }
            }
            State::Unparsed { sent, why } => {
                out.push(format!(
                    "{}; syntax gate rejected this edit, left out",
                    text::span(sent.0, sent.1)
                ));
                out.push(format!("!ERROR: {why}"));
            }
            State::Refused { sent, why } => {
                out.push(format!(
                    "{}; nothing of this file landed",
                    text::span(sent.0, sent.1)
                ));
                out.push(format!("!ERROR: {why}"));
            }
            State::Broken => {
                if let Some(error) = &row.error {
                    out.push(format!("!ERROR: {error}"));
                }
            }
        }
        marks.push(out.len());
    }
    (out.join("\n"), memo(rows, sheet), marks)
}

fn head(tool: &str, path: &str, landed: usize, total: usize) -> String {
    let verdict = if landed == 0 {
        "FAILED, NOTHING WRITTEN"
    } else if landed < total {
        "PARTLY FAILED"
    } else {
        "OK"
    };
    format!("{tool} {path}: {verdict}")
}

// The memo a front end draws from: one segment per edit, in the call's order.
fn memo(rows: &[Row], sheet: &Sheet<'_>) -> Value {
    let stains = lang::stains(sheet.real, sheet.base);
    let context = trimmed(rows);
    let mut segments = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let place = match &row.state {
            State::Applied { first, .. } => *first,
            State::Mismatch { now, .. } => now.0,
            State::Unparsed { sent, .. } => sent.0,
            _ => row.from,
        };
        segments.push(json!({
            "edit": row.index,
            "state": match row.state {
                State::Applied { .. } => "applied",
                _ => "rejected",
            },
            "fromLine": row.from,
            "atLine": place,
            "old": masked(row.from, &row.old),
            "new": masked(place, &row.new),
            "error": row.error,
            "before": run_json(&context[at].before),
            "after": run_json(&context[at].after),
            "spans": excerpt_stains(&stains, &context[at]),
        }));
    }
    json!({ "segments": segments })
}

fn excerpt_stains(stains: &[lang::Stained], context: &Context) -> Value {
    let mut lines: Vec<usize> = Vec::new();
    for run in [&context.before, &context.after].into_iter().flatten() {
        lines.extend(run.lines.iter().map(|(at, _)| *at));
    }
    Value::Array(
        stains
            .iter()
            .filter(|one| lines.contains(&one.line))
            .map(lang::Stained::json)
            .collect(),
    )
}

// Deduplicate overlapping context excerpts across edits in file order.
fn trimmed(rows: &[Row]) -> Vec<Context> {
    let mut out: Vec<Context> = (0..rows.len()).map(|_| Context::default()).collect();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|at| rows[*at].from);

    let mut shown = 0usize;
    for (place, at) in order.iter().enumerate() {
        let row = &rows[*at];
        let opens = row.from;
        out[*at].before = row
            .context
            .before
            .as_ref()
            .and_then(|run| between(run, shown, opens.saturating_sub(1)));
        shown = shown.max((opens + row.old.len()).saturating_sub(1));
        let below = order
            .get(place + 1)
            .map_or(usize::MAX, |next| rows[*next].from.saturating_sub(1));
        out[*at].after = row
            .context
            .after
            .as_ref()
            .and_then(|run| between(run, shown, below));
        if let Some(run) = &out[*at].after
            && let Some((last, _)) = run.lines.last()
        {
            shown = shown.max(*last);
        }
    }
    out
}

fn between(run: &Run, above: usize, below: usize) -> Option<Run> {
    let kept: Vec<(usize, String)> = run
        .lines
        .iter()
        .filter(|(at, _)| *at > above && *at <= below)
        .cloned()
        .collect();
    (!kept.is_empty()).then_some(Run { lines: kept })
}

fn run_json(run: &Option<Run>) -> Value {
    match run {
        Some(run) => json!({
            "lines": run.lines.iter().map(|(at, text)| json!([at, mask::line(text)])).collect::<Vec<_>>(),
        }),
        None => Value::Null,
    }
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

// What the batch knows about one edit before its row is drawn.
pub(crate) struct Fate {
    pub at: (usize, usize),
    pub why: Option<Why>,
}

// One patch, as its own call's answer shows it.
pub(crate) fn row(
    patch: &Patch,
    fate: &Fate,
    lines: &[&str],
    base: &[String],
    table: &Table,
    base_table: &Table,
) -> Row {
    let from = patch.from_line;
    let sent = (from, patch.to_line);
    let context = excerpt(patch, base, base_table);
    let Some(why) = &fate.why else {
        let (first, last) = fate.at;
        let enclosing = if patch.cut {
            None
        } else {
            item::breadcrumb(table, first.saturating_sub(1), 2)
        };
        return Row {
            index: patch.index,
            from,
            old: patch.taken(base).to_vec(),
            new: text::take_lines(lines, first, last),
            error: None,
            context,
            state: State::Applied {
                first,
                last,
                item: enclosing,
            },
        };
    };
    let (state, error) = match why {
        Why::Overlap => (State::Overlap, "OVERLAP".to_string()),
        Why::Mismatch(why) => (State::Mismatch { sent, now: fate.at }, why.clone()),
        Why::Unparsed(why) => (
            State::Unparsed {
                sent,
                why: why.clone(),
            },
            why.clone(),
        ),
        Why::Shadowed(why) => (
            State::Refused {
                sent,
                why: why.clone(),
            },
            why.clone(),
        ),
    };
    Row {
        index: patch.index,
        from,
        old: patch.taken(base).to_vec(),
        new: patch.new_lines.clone(),
        error: Some(error),
        context,
        state,
    }
}

// The outermost item around one patch frames it; only its skeleton lines are drawn so prose and function bodies stay out.
fn excerpt(patch: &Patch, base: &[String], table: &Table) -> Context {
    let Some(outer) = item::outermost(table, patch.from_line.saturating_sub(1)) else {
        return Context::default();
    };
    let before = Doc::skeleton_run(
        base,
        table,
        outer.first(),
        patch.from_line.saturating_sub(1),
    );
    let after = Doc::skeleton_run(base, table, patch.to_line + 1, outer.last());
    Context {
        before: (!before.is_empty()).then_some(Run { lines: before }),
        after: (!after.is_empty()).then_some(Run { lines: after }),
    }
}
