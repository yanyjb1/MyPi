// The card itself: name dispatch, the frame primitives, and the shared text helpers.

use std::sync::Arc;

use ratatui::style::Modifier;
use serde_json::Value;

use super::super::super::local::content::Block;
use super::super::super::prefetch::color;
use super::super::super::row::{self, Ink, Lead, Row, Run};
use super::super::super::spans::Spans;
use super::super::fold::breaks;
use super::super::opts::Opts;
use super::super::segment;
use super::fold;
use super::tool::{Section, ToolBlock, ToolOutcome};
use super::{alias, browser, draft, file, kairos, mcp, partial, task, todo};
use crate::ui::tui::text::{bytes, display_width, glyphs as g, take_width};
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::theme::fixed;

// One tool exchange as rows: prose, then the card or the one-line form.
pub fn node(block: &Block, paired: Option<&Block>, opts: &Opts, width: usize) -> Vec<Row> {
    let name = block.name.as_deref().unwrap_or_default();
    let args = block.args.as_deref().unwrap_or_default();
    let details = paired.and_then(details_of);
    let outcome = paired.map(|result| outcome_of(result, details.as_ref()));
    let mut out = Vec::new();

    if name == "todo" {
        out.extend(todo::marker(args, outcome));
        return done(out, block);
    }
    if name == "read" || name == "cd" {
        out.extend(match name {
            "read" => file::read_line(args, outcome, opts.cwd),
            _ => file::cd_line(args, outcome, opts.cwd),
        });
        return done(out, block);
    }
    if name == "alias" {
        out.extend(alias::block(args, outcome));
        return done(out, block);
    }
    if name == "task" {
        out.extend(task::block(args, outcome, opts.cwd));
        return done(out, block);
    }
    if name == "mcp"
        && let Some(rows) = mcp::inline(args, outcome)
    {
        out.extend(rows);
        return done(out, block);
    }
    if name == "final"
        && let Some(rows) = draft::inline(args, outcome)
    {
        out.extend(rows);
        return done(out, block);
    }
    if name == "browser"
        && let Some(rows) = browser::inline(args, outcome)
    {
        out.extend(rows);
        return done(out, block);
    }
    let tool = ToolBlock {
        name,
        args,
        intent: block.intent.as_deref(),
        result: outcome,
        expanded: opts.tool,
        budget: opts.fold,
        width,
        syntax: opts.syntax,
    };
    if name == "kairos"
        && let Some(rows) = kairos::inline(&tool)
    {
        out.extend(rows);
        return done(out, block);
    }
    out.extend(card(
        tool,
        outcome.is_none_or(|o| o.ok.is_none()),
        opts.fold,
        width,
    ));
    done(out, block)
}

// The truncation line: after the family's own rows, outside every fold.
fn done(mut rows: Vec<Row>, block: &Block) -> Vec<Row> {
    if let Some(t) = block.truncated {
        let text = format!(
            "[{} lines & {} truncated, see the #ref later]",
            t.lines,
            bytes(t.bytes)
        );
        rows.push(Row::of(Lead::None, vec![Run::fixed(text, fixed::DIM)]));
    }
    rows
}

// Columns a line number takes, the way the card gutter always sized itself.
pub(super) const GUTTER_MIN: usize = 3;

// A block of markdown as the conversation lays it: prose wrapped at this width, a fenced block colored, a table laid out. Every source line carries its number; a table's layout has no source line per row, so only its first row is numbered. The card draws its own left edge, so every row loses its lead.
pub(super) fn markdown_numbered(text: &str, width: usize) -> Vec<Row> {
    let gutter = gutter_of(text);
    let avail = width.saturating_sub(gutter + 1).max(1);
    let mut out: Vec<Row> = Vec::new();
    let first = line_of(text, 0);
    for cut in segment::split_from(text, 0, first, Arc::new(Spans::default())) {
        let start = line_of(text, cut.at);
        for (at, group) in color::rows_grouped(&cut.seg, avail, false)
            .into_iter()
            .enumerate()
        {
            for (i, row) in group.into_iter().enumerate() {
                let head = if i == 0 {
                    Run::fixed(format!("{:>gutter$} ", start + at), fixed::DIM)
                } else {
                    Run::fixed(" ".repeat(gutter + 1), fixed::DIM)
                };
                let mut runs = vec![head];
                runs.extend(row.runs);
                out.push(Row::of(Lead::None, runs));
            }
        }
    }
    out
}

// Columns the numbers of this text take.
pub(super) fn gutter_of(text: &str) -> usize {
    text.lines().count().to_string().len().max(GUTTER_MIN)
}

// The 1-based source line a byte offset sits on.
fn line_of(text: &str, at: usize) -> usize {
    let at = at.min(text.len());
    text.as_bytes()[..at]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

// Break every row at the columns the card leaves; a continued row starts at the card's own left edge, with no marker and no extra indent.
pub(super) fn wrap_rows(rows: Vec<Row>, width: usize) -> Vec<Row> {
    let width = width.max(1);
    let mut out: Vec<Row> = Vec::new();
    for row in rows {
        let text: String = row.runs.iter().map(|run| run.text.as_str()).collect();
        let cuts = breaks(&text, width.saturating_sub(row.lead.width()));
        if cuts.is_empty() {
            out.push(row);
            continue;
        }
        out.extend(row::split(&row.runs, &cuts, row.lead));
    }
    out
}

// Header, labeled sections, closing edge.
fn card(block: ToolBlock<'_>, tail: bool, budget: usize, width: usize) -> Vec<Row> {
    let edge = block.edge();
    let bg = block.bg();
    let header = block.header();
    frame(
        header,
        edge,
        bg,
        block.sections(),
        block.expanded,
        tail,
        budget,
        width,
    )
}

// One card's rows: a labeled header, every section folded to its budget, the closing edge.
pub(super) fn frame(
    header: Row,
    edge: Ink,
    bg: Ink,
    mut sections: Vec<Section>,
    expanded: bool,
    tail: bool,
    budget: usize,
    width: usize,
) -> Vec<Row> {
    let mut out = vec![card_edge_labeled(edge, bg, width, header)];
    for (index, section) in sections.iter_mut().enumerate() {
        let rows = std::mem::take(&mut section.lines);
        section.lines = fold::fold(rows, budget, expanded, tail && index > 0);
    }
    for (i, section) in sections.into_iter().enumerate() {
        if i > 0 || section.label.is_some() {
            out.push(match section.label {
                Some(label) => card_edge_labeled(
                    edge,
                    bg,
                    width,
                    Row::of(Lead::None, vec![Run::fixed(label, fixed::TOOL_TITLE)]),
                ),
                None => card_edge(edge, bg, width),
            });
        }
        for line in section.lines {
            out.push(card_row(line, edge, bg, width));
        }
    }
    out.push(card_edge(edge, bg, width));
    out
}

// The body of a result that has one, or the placeholder.
pub(crate) fn output_lines(text: &str) -> Vec<Row> {
    if text.trim().is_empty() {
        return vec![Row::of(
            Lead::None,
            vec![Run::fixed("(no output)", fixed::MUTED)],
        )];
    }
    text.lines()
        .map(|line| Row::of(Lead::None, vec![Run::fixed(line, fixed::TOOL_OUTPUT)]))
        .collect()
}

// The last rows a running result shows: the fold keeps the tail, so only it is built.
pub(crate) fn output_tail(text: &str, budget: usize) -> Vec<Row> {
    if text.trim().is_empty() {
        return vec![Row::of(
            Lead::None,
            vec![Run::fixed("(no output)", fixed::MUTED)],
        )];
    }
    let budget = budget.max(3);
    text.lines()
        .rev()
        .take(budget)
        .collect::<Vec<&str>>()
        .into_iter()
        .rev()
        .map(|line| Row::of(Lead::None, vec![Run::fixed(line, fixed::TOOL_OUTPUT)]))
        .collect()
}

// The text inside a card when the call failed: every non-empty line, in the error ink.
pub(crate) fn error_body(text: &str) -> Vec<Row> {
    if text.trim().is_empty() {
        return output_lines(text);
    }
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| Row::of(Lead::None, vec![Run::fixed(line, fixed::ERR)]))
        .collect()
}

// The call as JSON, its intent left to the header, or as written when it does not parse.
pub(crate) fn default_call(args: &str) -> Vec<Row> {
    let value = call_args(args).filter(|v| match v {
        Value::Object(object) => object.keys().any(|key| key != "intent"),
        _ => true,
    });
    let text = match value {
        Some(mut v) => {
            if let Value::Object(object) = &mut v {
                object.remove("intent");
            }
            serde_json::to_string_pretty(&v).unwrap_or_else(|_| args.to_string())
        }
        None => args.to_string(),
    };
    text.lines()
        .map(|line| Row::of(Lead::None, vec![Run::plain(line)]))
        .collect()
}

// The path a file tool names, on one line.
pub(crate) fn path_of(b: &ToolBlock<'_>) -> Option<String> {
    partial::text(b.args, "path")
        .filter(|path| !path.trim().is_empty())
        .map(|path| one_line(&path))
}

// A tab takes three columns; the terminal's own stops would break every gutter.
pub(crate) fn expand_tabs(text: &str) -> String {
    text.replace('\t', "   ")
}

// The tab's glyph, padded to the columns `expand_tabs` gives it.
const TAB_MARK: &str = " → ";

// Split off the indentation, drawn as one `·` per space and a three-column arrow per tab.
pub(crate) fn indentation(text: &str) -> (String, String) {
    let lead = text.len() - text.trim_start_matches([' ', '\t']).len();
    let (head, rest) = text.split_at(lead);
    (glyphs(head), expand_tabs(rest))
}

// The indentation's own glyphs: one `·` per space, a three-column arrow per tab.
pub(super) fn glyphs(lead: &str) -> String {
    let mut out = String::new();
    for ch in lead.chars() {
        match ch {
            '\t' => out.push_str(TAB_MARK),
            _ => out.push_str(g::INDENT),
        }
    }
    out
}

// The sign and the line number, right-aligned together, then the bar.
pub(crate) fn gutter(sign: char, at: Option<usize>, width: usize) -> String {
    if width == 0 {
        return format!("{sign} ");
    }
    let text = match at {
        Some(number) => format!("{sign}{number}"),
        None => sign.to_string(),
    };
    format!("{text:>pad$}│", pad = width + 1)
}

pub(crate) fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

pub(crate) fn non_empty_lines(text: &str) -> usize {
    non_empty_text_lines(text).len()
}

pub(crate) fn non_empty_text_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(String::from)
        .collect()
}

pub(crate) fn short_url(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    truncate(&one_line(rest), 60)
}

pub(crate) fn truncate(text: &str, max: usize) -> String {
    let (cut, w) = take_width(text, max);
    if w < display_width(text) {
        format!("{cut}…")
    } else {
        text.to_string()
    }
}

pub(crate) use crate::ui::tui::text::relative as relativize;

// A call's arguments as an object.
pub(crate) fn call_args(args: &str) -> Option<Value> {
    serde_json::from_str(args).ok()
}

pub(crate) fn arg_bool(args: &str, key: &str) -> Option<bool> {
    call_args(args)?.get(key)?.as_bool()
}

// A value that may have arrived as a string holding JSON; the server reads that shape too.
pub(crate) fn loose(value: &Value) -> Value {
    match value {
        Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| value.clone()),
        other => other.clone(),
    }
}

pub(crate) fn arg_str(args: &str, key: &str) -> Option<String> {
    Some(call_args(args)?.get(key)?.as_str()?.to_string())
}

// One argument as text: strings bare, numbers and flags spelled out.
pub(crate) fn arg_scalar(args: &str, key: &str) -> Option<String> {
    let value = call_args(args)?.get(key)?.clone();
    Some(match value {
        Value::String(text) => text,
        Value::Null => return None,
        other => other.to_string(),
    })
}

// The memo a tool result carries, decoded.
pub(crate) fn details_of(result: &Block) -> Option<Value> {
    result
        .memo
        .as_deref()
        .and_then(|memo| serde_json::from_str(memo).ok())
}

// The coordinates a memo value carries: the list itself, or the list under `spans`.
pub(super) fn spans_of(value: Option<&Value>, syntax: &Syntax) -> Spans {
    let Some(value) = value else {
        return Spans::default();
    };
    let own = Spans::from_value(value, syntax);
    if !own.is_empty() {
        return own;
    }
    value
        .get("spans")
        .map(|one| Spans::from_value(one, syntax))
        .unwrap_or_default()
}

// Every file's coordinates in a memo, each with the path it names.
pub(super) fn spans_by_path(value: Option<&Value>, syntax: &Syntax) -> Vec<(String, Spans)> {
    let Some(value) = value else {
        return Vec::new();
    };
    let found = Spans::by_path(value, syntax);
    match found.is_empty() {
        true => value
            .get("spans")
            .map(|one| Spans::by_path(one, syntax))
            .unwrap_or_default(),
        false => found,
    }
}

// The coordinates of the file a `==> path` line names: the memo holds absolute paths, the answer the model's own spelling, so either one may end the other.
pub(super) fn file_spans<'a>(table: &'a [(String, Spans)], path: &str) -> Option<&'a Spans> {
    table
        .iter()
        .find(|(held, _)| held.ends_with(path) || path.ends_with(held.as_str()))
        .map(|(_, spans)| spans)
}

pub(crate) fn outcome_of<'a>(result: &'a Block, details: Option<&'a Value>) -> ToolOutcome<'a> {
    let items = result.ok.as_deref().unwrap_or_default();
    ToolOutcome {
        text: result.result.as_deref().unwrap_or_default(),
        items,
        ok: result
            .ok
            .as_ref()
            .map(|items| items.iter().all(|item| item.ok)),
        details,
        duration_ms: result.duration_ms.max(0) as u64,
    }
}

fn tinted(text: impl Into<String>, ink: Ink) -> Run {
    Run::with(text, Some(ink), Modifier::empty())
}

fn runs_width(runs: &[Run]) -> usize {
    runs.iter().map(Run::width).sum()
}

// Every run on this card's fill.
fn on_bg(row: Row, bg: Ink) -> Row {
    Row {
        lead: row.lead,
        runs: row.runs.into_iter().map(|run| run.fill(bg)).collect(),
    }
}

// Longer rows lose their tail.
fn clip_runs(runs: Vec<Run>, max: usize) -> Vec<Run> {
    let mut out = Vec::new();
    let mut used = 0usize;
    for run in runs {
        let w = run.width();
        if used + w <= max {
            used += w;
            out.push(run);
        } else {
            let keep = max.saturating_sub(used);
            if keep > 0 {
                let (cut, _) = take_width(&run.text, keep);
                out.push(Run {
                    text: cut,
                    ink: run.ink,
                    bg: run.bg,
                    attrs: run.attrs,
                });
            }
            break;
        }
    }
    out
}

// Spaces up to `width`, on the card's fill.
fn pad_to(mut row: Row, width: usize, fill: Ink) -> Row {
    let used = row.width();
    if used < width {
        row.push(Run::plain(" ".repeat(width - used)).fill(fill));
    }
    row
}

fn card_edge(edge: Ink, bg: Ink, width: usize) -> Row {
    if width < 8 {
        let dashes = width.saturating_sub(4);
        return on_bg(
            Row::of(
                Lead::None,
                vec![
                    tinted("+-", edge),
                    tinted("-".repeat(dashes), edge),
                    tinted("-+", edge),
                ],
            ),
            bg,
        );
    }
    let mid = width - 7;
    on_bg(
        Row::of(
            Lead::None,
            vec![
                tinted("+-", edge),
                tinted("- ", edge),
                tinted("-".repeat(mid), edge),
                tinted(" -+", edge),
            ],
        ),
        bg,
    )
}

fn card_edge_labeled(edge: Ink, bg: Ink, width: usize, label: Row) -> Row {
    let budget = width.saturating_sub(7);
    if budget == 0 {
        return card_edge(edge, bg, width);
    }
    let mut shown = if runs_width(&label.runs) > budget {
        clip_runs(label.runs, budget)
    } else {
        label.runs
    };
    let used = runs_width(&shown);
    let mut out = vec![tinted("+- ", edge)];
    out.append(&mut shown);
    if used > 0 {
        out.push(tinted(" ", edge));
    }
    out.push(tinted("-".repeat(budget.saturating_sub(used)), edge));
    out.push(tinted(" -+", edge));
    on_bg(Row::of(Lead::None, out), bg)
}

fn card_row(content: Row, edge: Ink, bg: Ink, width: usize) -> Row {
    let inner = width.saturating_sub(4);
    let mut runs: Vec<Run> = content
        .runs
        .into_iter()
        .map(|mut run| {
            run.text = crate::ansi::strip_ansi(&run.text);
            run
        })
        .collect();
    if runs_width(&runs) > inner {
        runs = clip_runs(runs, inner);
    }
    let mut row = Row::of(Lead::None, vec![tinted("| ", edge)]);
    row.runs.extend(runs);
    let mut row = pad_to(row, width.saturating_sub(2), bg);
    row.push(tinted(" |", edge));
    on_bg(row, bg)
}
