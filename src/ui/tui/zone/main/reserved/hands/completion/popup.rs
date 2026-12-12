// The completion popup: the candidate list shown above the input container, its first character aligned to exactly the cursor's column.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::engine::{CandidateKind, CompletionPopup, VisibleRow};
use crate::ui::tui::theme::{Accent, fixed};

// The two columns a command row spends on its selection marker, immediately left of the anchor column.
const MARKER_W: usize = 2;

// The popup's rendering result.
pub struct PopupView {
    // Rows top to bottom, already carrying their leading indent; the caller adds none, and screen order is never reversed.
    pub lines: Vec<Line<'static>>,
}

// Render the popup; empty content returns nothing, `avail` is the row capacity.
pub fn render(
    popup: &CompletionPopup,
    term_w: u16,
    avail: usize,
    anchor_col: usize,
    accent: &Accent,
) -> PopupView {
    let visible = popup.visible(avail);
    if visible.is_empty() {
        return PopupView { lines: Vec::new() };
    }

    // Locked height: pad with blank rows when candidates shrink, so the reserved area stays put.
    let target = popup.locked_height().unwrap_or(visible.len());

    let inner = crate::ui::tui::zone::main::geometry::inner_width(term_w);

    // Content width feeds the overflow rule: a row running past the inner edge pulls the whole popup left to land on that edge.
    let popup_w = visible
        .iter()
        .map(|r| row_content_width(r.name, r.detail))
        .max()
        .unwrap_or(0);
    let anchor_col = if anchor_col + popup_w > inner {
        inner.saturating_sub(popup_w)
    } else {
        anchor_col
    };

    // Descriptions are one column across every row: pad names to the widest so every description lands on the same x.
    let name_col = visible
        .iter()
        .filter(|r| r.kind == CandidateKind::Command && !r.detail.is_empty())
        .map(|r| crate::ui::tui::text::display_width(r.name))
        .max()
        .unwrap_or(0);

    let mut lines: Vec<Line<'static>> = Vec::with_capacity(visible.len());

    for row in visible {
        let VisibleRow {
            kind,
            name,
            hits,
            detail,
            selected,
            is_dir,
        } = row;
        // Every row hangs off the same anchor; `>` and its trailing space are paid out of the two columns to the left.
        let mut spans: Vec<ratatui::text::Span<'static>> = Vec::new();
        spans.push(Span::raw(" ".repeat(anchor_col.saturating_sub(MARKER_W))));
        spans.push(if selected {
            accent.span("> ")
        } else {
            Span::raw("  ")
        });

        // The name is a run of spans: matched characters accent, the rest normal, so the list shows why each candidate is in it.
        spans.extend(name_spans(kind, name, hits, is_dir, selected, accent));

        if !detail.is_empty() {
            let pad = name_col.saturating_sub(crate::ui::tui::text::display_width(name));
            spans.push(Span::raw(format!("{}  ", " ".repeat(pad))));
            spans.push(muted(detail));
        }

        lines.push(Line::from(spans));
    }

    // Pad blank placeholder rows up to the locked height.
    while lines.len() < target {
        lines.push(Line::from(""));
    }

    PopupView { lines }
}

// Split a candidate name into accented and plain runs: a command's whole name is accent with its `/` drawn blank, plain names accent only the matched characters, and the selected row wears the accent whole.
fn name_spans(
    kind: CandidateKind,
    name: &str,
    hits: &[usize],
    is_dir: bool,
    selected: bool,
    accent: &Accent,
) -> Vec<ratatui::text::Span<'static>> {
    if kind == CandidateKind::Command {
        return vec![Span::raw(" "), accent.span(&name[1..])];
    }
    if selected {
        return vec![accent.span(name)];
    }
    let chars: Vec<char> = name.chars().collect();
    // The trailing directory slash is decoration the matcher never looked at, so it is never accented.
    let name_len = if is_dir {
        chars.len().saturating_sub(1)
    } else {
        chars.len()
    };
    if hits.is_empty() {
        return vec![Span::raw(name.to_string())];
    }
    let hit = |i: usize| hits.binary_search(&i).is_ok();
    let mut spans: Vec<ratatui::text::Span<'static>> = Vec::new();
    let mut run = String::new();
    let mut run_hit = hit(0);
    for (i, &c) in chars.iter().enumerate() {
        let this_hit = i < name_len && hit(i);
        if this_hit != run_hit {
            if !run.is_empty() {
                spans.push(if run_hit {
                    accent.span(std::mem::take(&mut run))
                } else {
                    Span::raw(std::mem::take(&mut run))
                });
            }
            run_hit = this_hit;
        }
        run.push(c);
    }
    if !run.is_empty() {
        spans.push(if run_hit {
            accent.span(run)
        } else {
            Span::raw(run)
        });
    }
    spans
}

// Width of a row's content in display columns, ignoring the shared leading indent; used only for the overflow decision.
fn row_content_width(name: &str, detail: &str) -> usize {
    let name_w = crate::ui::tui::text::display_width(name);
    if detail.is_empty() {
        return name_w + MARKER_W;
    }
    name_w + 2 + crate::ui::tui::text::display_width(detail) + MARKER_W
}

fn muted(text: impl Into<String>) -> ratatui::text::Span<'static> {
    ratatui::text::Span::styled(text.into(), Style::new().fg(fixed::MUTED))
}
