// The renderer contract: one exchange as the renderers see it, and the family table.

use ratatui::style::Modifier;
use serde_json::Value;

use super::super::super::local::content::{Block, ItemOk};
use super::super::super::row::{Row, Run};
use super::super::super::spans::Spans;
use super::frame::{Body, body, default_call, non_empty_lines, one_line};
use super::state::State;
use super::{Args, browser, context, draft, edit, file, grep, kairos, mcp, memo, search, shell};
use crate::ui::tui::text::duration;
use crate::ui::tui::text::glyphs as g;
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::theme::fixed;

// What a paired result says about the call.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ToolOutcome<'a> {
    pub text: &'a str,
    // One entry per item the call's arguments named.
    pub items: &'a [ItemOk],
    // `None` while the call is still running.
    pub ok: Option<bool>,
    pub details: Option<&'a Value>,
    pub duration_ms: u64,
}

impl<'a> ToolOutcome<'a> {
    // One stored result, with its memo decoded once by the caller.
    pub(crate) fn of(result: &'a Block, details: Option<&'a Value>) -> ToolOutcome<'a> {
        ToolOutcome {
            text: result.result.as_deref().unwrap_or_default(),
            items: result.ok.as_deref().unwrap_or_default(),
            ok: result
                .ok
                .as_ref()
                .map(|items| items.iter().all(|item| item.ok)),
            details,
            duration_ms: result.duration_ms.max(0) as u64,
        }
    }

    pub(crate) fn details_arr(&self) -> &'a [Value] {
        self.details
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    // The failure text of every item that failed, in the call's order.
    pub(crate) fn failure_text(&self) -> String {
        self.items
            .iter()
            .filter_map(|item| item.error.as_deref())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

// One tool exchange as the renderers see it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ToolBlock<'a> {
    pub name: &'a str,
    pub args: &'a Args<'a>,
    pub intent: Option<&'a str>,
    pub result: Option<ToolOutcome<'a>>,
    pub expanded: bool,
    // Rows a head or a tail may take before it folds.
    pub budget: usize,
    pub width: usize,
    pub syntax: &'a Syntax,
}

impl ToolBlock<'_> {
    // The columns a row may take inside the frame.
    pub(crate) fn inner_width(&self) -> usize {
        self.width.saturating_sub(4)
    }

    pub(crate) fn spans(&self) -> Spans {
        Spans::from_value(self.result.and_then(|o| o.details), self.syntax)
    }

    fn renderer(&self) -> &'static dyn ToolRenderer {
        renderer_for(self.name)
    }

    pub(super) fn state(&self) -> State {
        State::of(self.result)
    }

    pub(super) fn header(&self) -> Row {
        let r = self.renderer();
        let shown = r.label(self).unwrap_or_else(|| self.name.to_string());
        let mut runs = head(self.state(), &shown);
        if let Some(title) = r.title(self) {
            runs.push(Run::fixed(format!(": {title}"), fixed::TOOL_TITLE));
            return Row::line(runs);
        }
        if r.quiet(self) {
            if let Some(path) = r.path(self) {
                runs.push(Run::fixed(format!(" {path}"), fixed::TOOL_PATH));
            }
            return Row::line(runs);
        }
        if let Some(intent) = self.intent.filter(|intent| !intent.trim().is_empty()) {
            runs.push(Run::fixed(format!(": {}", one_line(intent)), fixed::MUTED));
        }
        if let Some(path) = r.path(self) {
            runs.push(Run::fixed(format!(" {} ", g::SEP), fixed::DIM));
            runs.push(Run::fixed(path, fixed::TOOL_PATH));
        }
        for m in self.meta() {
            runs.push(Run::fixed(format!(" {} {m}", g::SEP), fixed::DIM));
        }
        Row::line(runs)
    }

    fn meta(&self) -> Vec<String> {
        let r = self.renderer();
        let mut out = r.meta(self);
        if let Some(o) = self.result {
            if let Some(m) = r.result_measure(o) {
                out.push(m);
            }
            if o.duration_ms >= 1_000 {
                out.push(duration(o.duration_ms));
            }
        }
        out
    }

    pub(super) fn sections(&self) -> Vec<Section> {
        let r = self.renderer();
        let mut out = Vec::new();
        let call = r.call_body(self);
        if !call.is_empty() {
            out.push(Section {
                label: None,
                lines: call,
            });
        }
        if let Some(o) = self.result {
            out.extend(r.result_sections(self, o));
        }
        out.retain(|s| !s.lines.is_empty());
        out
    }
}

// One run of what a card shows, under a label it may carry.
pub(crate) struct Section {
    pub label: Option<&'static str>,
    pub lines: Vec<Row>,
}

impl Section {
    pub(crate) fn one(lines: Vec<Row>) -> Vec<Section> {
        vec![Section { label: None, lines }]
    }
}

// What one tool family draws for the call and for the result.
pub(crate) trait ToolRenderer {
    fn label(&self, _b: &ToolBlock<'_>) -> Option<String> {
        None
    }

    fn title(&self, _b: &ToolBlock<'_>) -> Option<String> {
        None
    }

    fn meta(&self, _b: &ToolBlock<'_>) -> Vec<String> {
        Vec::new()
    }

    fn path(&self, _b: &ToolBlock<'_>) -> Option<String> {
        None
    }

    fn quiet(&self, _b: &ToolBlock<'_>) -> bool {
        false
    }

    fn result_measure(&self, o: ToolOutcome<'_>) -> Option<String> {
        let lines = non_empty_lines(o.text);
        (lines > 1).then(|| format!("{lines} lines"))
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        default_call(b.args)
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        let spec = match o.ok {
            Some(false) => Body::Err,
            None if !b.expanded => Body::Tail(b.budget),
            _ => Body::Out,
        };
        let lines = match o.ok {
            Some(false) => body(&o.failure_text(), spec),
            _ => body(o.text, spec),
        };
        Section::one(lines)
    }
}

struct Fallback;
impl ToolRenderer for Fallback {}

fn renderer_for(name: &str) -> &'static dyn ToolRenderer {
    match name {
        "shell" => &shell::Shell,
        "edit" | "splice" => &edit::Edit,
        "read" | "write" | "cd" => &file::FileTools,
        "grep" => &grep::Grep,
        "browser" => &browser::Browser,
        "search" => &search::Search,
        "context" => &context::Context,
        "memo" => &memo::Memo,
        "mcp" => &mcp::Call,
        "kairos" => &kairos::Payload,
        "final" => &draft::Draft,
        _ => &Fallback,
    }
}

// The status glyph and a bold title, for the one-line forms.
pub(crate) fn head(state: State, label: &str) -> Vec<Run> {
    vec![
        Run::with(state.glyph(), Some(state.glyph_ink()), Modifier::empty()),
        Run::fixed(format!(" {label}"), fixed::TOOL_TITLE).bold(),
    ]
}

// Paint a command or text block line by line, with an optional `$ ` prompt on the first line.
pub(crate) fn command_rows(text: &str, spans: &Spans, prompt: bool) -> Vec<Row> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    text.lines()
        .enumerate()
        .map(|(i, line)| {
            let mut runs = Vec::new();
            if i == 0 && prompt {
                runs.push(Run::fixed("$ ", fixed::DIM));
            }
            runs.extend(spans.paint(line, i + 1));
            Row::line(runs)
        })
        .collect()
}

// The failure text under a one-line form: the card body, shifted under the title.
pub(crate) fn error_under(result: Option<ToolOutcome<'_>>) -> Vec<Row> {
    let Some(o) = result.filter(|o| o.ok == Some(false)) else {
        return Vec::new();
    };
    shifted(body(&o.failure_text(), Body::Err))
}

// The failure section a card shows in place of its own body, when the call failed.
pub(crate) fn failed_section(o: &ToolOutcome<'_>) -> Option<Vec<Section>> {
    (o.ok == Some(false)).then(|| Section::one(body(&o.failure_text(), Body::Err)))
}

// One item's failure text under its own row; nothing when that item answered.
pub(crate) fn item_error(result: Option<ToolOutcome<'_>>, index: usize) -> Vec<Row> {
    match result
        .and_then(|o| o.items.get(index))
        .and_then(|item| item.error.as_deref())
    {
        Some(text) => shifted(body(text, Body::Err)),
        None => Vec::new(),
    }
}

// Rows moved under a title: the one-line form's own left margin.
fn shifted(rows: Vec<Row>) -> Vec<Row> {
    rows.into_iter()
        .map(|mut row| {
            if let Some(first) = row.runs.first_mut() {
                first.text.insert_str(0, "  ");
            }
            row
        })
        .collect()
}
