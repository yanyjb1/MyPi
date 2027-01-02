// The card itself: name dispatch, the frame it draws, and the text helpers every family shares.

use std::sync::Arc;

use ratatui::style::Modifier;
use serde_json::Value;

use super::super::super::local::content::Block;
use super::super::super::prefetch::color;
use super::super::super::row::{self, Ink, Row, Run};
use super::super::super::spans::Spans;
use super::super::opts::Opts;
use super::super::segment;
use super::fold;
use super::tool::{Section, ToolBlock, ToolOutcome};
use super::{Args, alias, browser, draft, file, kairos, mcp, task, todo};
use crate::ui::tui::text::{bytes, glyphs as g};
use crate::ui::tui::theme::fixed;

// One card's edge, fill and width: what every row of it is painted onto.
#[derive(Clone, Copy)]
pub(super) struct Canvas {
    pub edge: Ink,
    pub bg: Ink,
    pub width: usize,
    inner: usize,
}

impl Canvas {
    pub(super) fn new(edge: Ink, bg: Ink, width: usize) -> Canvas {
        Canvas {
            edge,
            bg,
            width,
            inner: width.saturating_sub(4),
        }
    }

    // Every run on this card's fill.
    fn on_bg(&self, mut row: Row) -> Row {
        for run in &mut row.runs {
            run.bg = Some(self.bg);
        }
        row
    }

    // The plain edge, narrow or wide.
    fn edge_row(&self) -> Row {
        let edge = self.edge;
        let runs = if self.width < 8 {
            vec![
                tinted("+-", edge),
                tinted("-".repeat(self.width.saturating_sub(4)), edge),
                tinted("-+", edge),
            ]
        } else {
            vec![
                tinted("+-", edge),
                tinted("- ", edge),
                tinted("-".repeat(self.width - 7), edge),
                tinted(" -+", edge),
            ]
        };
        self.on_bg(Row::line(runs))
    }

    // The edge with a label inside it: the label gives way first.
    fn edge_labeled(&self, label: Row) -> Row {
        let budget = self.width.saturating_sub(7);
        if budget == 0 {
            return self.edge_row();
        }
        let mut shown = label.runs;
        if runs_width(&shown) > budget {
            shown = row::clip_runs(shown, budget);
        }
        let used = runs_width(&shown);
        let mut out = vec![tinted("+- ", self.edge)];
        out.append(&mut shown);
        if used > 0 {
            out.push(tinted(" ", self.edge));
        }
        out.push(tinted("-".repeat(budget.saturating_sub(used)), self.edge));
        out.push(tinted(" -+", self.edge));
        self.on_bg(Row::line(out))
    }

    // One body row: the left edge, the content clipped to the inside, the right edge.
    fn row(&self, content: Row) -> Row {
        let mut runs: Vec<Run> = content
            .runs
            .into_iter()
            .map(|mut run| {
                run.text = crate::ansi::strip_ansi(&run.text);
                run
            })
            .collect();
        if runs_width(&runs) > self.inner {
            runs = row::clip_runs(runs, self.inner);
        }
        let mut row = Row::line(vec![tinted("| ", self.edge)]);
        row.runs.extend(runs);
        row.pad_to(self.width.saturating_sub(2), self.bg);
        row.push(tinted(" |", self.edge));
        self.on_bg(row)
    }

    // Header, labeled sections, closing edge.
    pub(super) fn lay(
        &self,
        header: Row,
        mut sections: Vec<Section>,
        expanded: bool,
        tail: bool,
        budget: usize,
    ) -> Vec<Row> {
        let mut out = vec![self.edge_labeled(header)];
        for (index, section) in sections.iter_mut().enumerate() {
            let rows = std::mem::take(&mut section.lines);
            section.lines = fold::fold(rows, budget, expanded, tail && index > 0);
        }
        for (i, section) in sections.into_iter().enumerate() {
            if i > 0 || section.label.is_some() {
                out.push(match section.label {
                    Some(label) => {
                        self.edge_labeled(Row::line(vec![Run::fixed(label, fixed::TOOL_TITLE)]))
                    }
                    None => self.edge_row(),
                });
            }
            for line in section.lines {
                out.push(self.row(line));
            }
        }
        out.push(self.edge_row());
        out
    }
}

// One tool exchange as rows: prose, then the card or the one-line form.
pub fn node(block: &Block, paired: Option<&Block>, opts: &Opts, width: usize) -> Vec<Row> {
    let name = block.name.as_deref().unwrap_or_default();
    let args = Args::new(block.args.as_deref().unwrap_or_default());
    let details = paired
        .and_then(|result| result.memo.as_deref())
        .and_then(|memo| serde_json::from_str::<Value>(memo).ok());
    let outcome = paired.map(|result| ToolOutcome::of(result, details.as_ref()));

    let inline = match name {
        "todo" => Some(todo::marker(&args, outcome)),
        "read" => Some(file::read_line(&args, outcome, opts.cwd)),
        "cd" => Some(file::cd_line(&args, outcome, opts.cwd)),
        "alias" => Some(alias::block(&args, outcome)),
        "task" => Some(task::block(&args, outcome, opts.cwd)),
        "mcp" => mcp::inline(&args, outcome),
        "final" => draft::inline(&args, outcome),
        "browser" => browser::inline(&args, outcome),
        "fetch" => Some(fetch_line(&args, outcome)),
        "skill" => Some(skill_line(&args, outcome)),
        _ => None,
    };
    let rows = match inline {
        Some(rows) => rows,
        None => {
            let tool = ToolBlock {
                name,
                args: &args,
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
                rows
            } else {
                let state = tool.state();
                let canvas = Canvas::new(state.edge(), state.bg(), width);
                let tail = outcome.is_none_or(|o| o.ok.is_none());
                canvas.lay(
                    tool.header(),
                    tool.sections(),
                    tool.expanded,
                    tail,
                    opts.fold,
                )
            }
        }
    };
    done(rows, block)
}

// One-line form for `fetch`: the URL fetched, an optional truncation marker, plus any error underneath.
fn fetch_line(args: &Args<'_>, result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let state = super::State::of(result);
    let mut runs = super::head(state, "Fetch");
    if let Some(url) = args.text("url").filter(|u| !u.trim().is_empty()) {
        let ink = if state == super::State::Err {
            fixed::ERR
        } else {
            fixed::TOOL_PATH
        };
        runs.push(Run::fixed(format!(": {}", one_line(&url)), ink));
    }
    if result.is_some_and(|o| fetch_truncated(o.text)) {
        runs.push(Run::fixed(" (truncated)", fixed::DIM));
    }
    let mut out = vec![Row::line(runs)];
    out.extend(super::error_under(result));
    out
}

fn fetch_truncated(text: &str) -> bool {
    text.lines().any(|line| {
        (line.starts_with("note: ") && line.ends_with(" and was truncated"))
            || line.starts_with("... (truncated; use `read` on ")
    })
}

// One-line form for `skill`: the skill name, plus any error underneath.
fn skill_line(args: &Args<'_>, result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let state = super::State::of(result);
    let mut runs = super::head(state, "Skill");
    if let Some(name) = args.text("name").filter(|n| !n.trim().is_empty()) {
        let ink = if state == super::State::Err {
            fixed::ERR
        } else {
            fixed::TOOL_PATH
        };
        runs.push(Run::fixed(format!(": {}", one_line(&name)), ink));
    }
    let mut out = vec![Row::line(runs)];
    out.extend(super::error_under(result));
    out
}

// The truncation line: after the family's own rows, outside every fold.
fn done(mut rows: Vec<Row>, block: &Block) -> Vec<Row> {
    if let Some(t) = block.truncated {
        let text = format!(
            "[{} lines & {} truncated, see the #ref later]",
            t.lines,
            bytes(t.bytes)
        );
        rows.push(Row::line(vec![Run::fixed(text, fixed::DIM)]));
    }
    rows
}

// Columns a line number takes, the way the card gutter always sized itself.
pub(super) const GUTTER_MIN: usize = 3;

// A block of markdown as the conversation lays it: prose wrapped at this width, a fenced block colored, a table laid out.
pub(super) fn markdown_numbered(text: &str, width: usize) -> Vec<Row> {
    let gutter = text.lines().count().to_string().len().max(GUTTER_MIN);
    let avail = width.saturating_sub(gutter + 1).max(1);
    let mut out: Vec<Row> = Vec::new();
    let first = line_of(text, 0);
    let source: Arc<str> = Arc::from(text);
    for cut in segment::split_from(&source, 0, first, Arc::new(Spans::default())) {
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
                out.push(Row::line(runs));
            }
        }
    }
    out
}

// The 1-based source line a byte offset sits on.
fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

// Break every row at the columns the card leaves; a continued row starts at the card's own left edge.
pub(super) fn wrap_rows(rows: Vec<Row>, width: usize) -> Vec<Row> {
    rows.into_iter()
        .flat_map(|row| row::wrap(row, width))
        .collect()
}

// How a result text becomes rows: whole, its tail, or the failed call's own words.
#[derive(Clone, Copy)]
pub(crate) enum Body {
    Out,
    Tail(usize),
    Err,
}

// One result text as rows, with the placeholder when it says nothing.
pub(crate) fn body(text: &str, spec: Body) -> Vec<Row> {
    let ink = match spec {
        Body::Err => fixed::ERR,
        Body::Out | Body::Tail(_) => fixed::TOOL_OUTPUT,
    };
    let text = match spec {
        Body::Tail(budget) => {
            let mut kept: Vec<&str> = text.lines().rev().take(budget.max(3)).collect();
            kept.reverse();
            kept.join("\n")
        }
        Body::Out | Body::Err => text.to_string(),
    };
    if text.trim().is_empty() {
        return vec![Row::line(vec![Run::fixed("(no output)", fixed::MUTED)])];
    }
    text.lines()
        .filter(|line| !matches!(spec, Body::Err) || !line.trim().is_empty())
        .map(|line| Row::line(vec![Run::fixed(line, ink)]))
        .collect()
}

// The call as JSON, its intent left to the header, or as written when it does not parse.
pub(crate) fn default_call(args: &Args<'_>) -> Vec<Row> {
    let value = args.value().filter(|v| match v {
        Value::Object(object) => object.keys().any(|key| key != "intent"),
        _ => true,
    });
    let text = match value {
        Some(mut v) => {
            if let Value::Object(object) = &mut v {
                object.remove("intent");
            }
            serde_json::to_string_pretty(&v).unwrap_or_else(|_| args.raw().to_string())
        }
        None => args.raw().to_string(),
    };
    text.lines()
        .map(|line| Row::line(vec![Run::plain(line)]))
        .collect()
}

// The path a file tool names, on one line.
pub(crate) fn path_of(b: &ToolBlock<'_>) -> Option<String> {
    b.args
        .text("path")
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
    lead.chars()
        .map(|ch| if ch == '\t' { TAB_MARK } else { g::INDENT })
        .collect()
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
    text.lines().filter(|line| !line.trim().is_empty()).count()
}

pub(crate) fn short_url(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    truncate(&one_line(rest), 60)
}

pub(crate) use crate::ui::tui::text::clip as truncate;

pub(crate) use crate::ui::tui::text::relative as relativize;

fn tinted(text: impl Into<String>, ink: Ink) -> Run {
    Run::with(text, Some(ink), Modifier::empty())
}

fn runs_width(runs: &[Run]) -> usize {
    runs.iter().map(Run::width).sum()
}
