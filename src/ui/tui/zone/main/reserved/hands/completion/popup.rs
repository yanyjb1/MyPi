// The completion popup: the candidate list shown above the input container, aligned to the cursor column.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::engine::{CandidateKind, CompletionPopup, VisibleRow};
use crate::ui::tui::text::{clip, display_width};
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::main::geometry::inner_width;

const MARKER_W: usize = 2;

pub fn render(
    popup: &CompletionPopup,
    term_w: u16,
    avail: usize,
    anchor_col: usize,
    accent: &Accent,
) -> Vec<Line<'static>> {
    let visible = popup.visible(avail);
    if visible.is_empty() {
        return Vec::new();
    }
    let target = popup.locked_height().unwrap_or(visible.len());
    let inner = inner_width(term_w);
    let name_w = visible
        .iter()
        .map(|r| MARKER_W + display_width(r.name))
        .max()
        .unwrap_or(0);
    // Clamp against name width only so a long detail clips instead of slamming the popup to column 0.
    let anchor_col = if anchor_col + name_w > inner {
        inner.saturating_sub(name_w)
    } else {
        anchor_col
    };
    let name_col = visible
        .iter()
        .filter(|r| !r.detail.is_empty())
        .map(|r| display_width(r.name))
        .max()
        .unwrap_or(0);
    let indent = " ".repeat(anchor_col.saturating_sub(MARKER_W));
    let detail_room = inner.saturating_sub(anchor_col + MARKER_W + name_col + 2);

    let mut lines: Vec<Line<'static>> = visible
        .into_iter()
        .map(|row| {
            let VisibleRow {
                kind,
                name,
                hits,
                detail,
                selected,
                is_dir,
            } = row;
            let mut spans = vec![
                Span::raw(indent.clone()),
                if selected {
                    accent.span("> ")
                } else {
                    Span::raw("  ")
                },
            ];
            spans.extend(name_spans(kind, name, hits, is_dir, selected, accent));
            if !detail.is_empty() && detail_room > 0 {
                let pad = name_col.saturating_sub(display_width(name));
                spans.push(Span::raw(format!("{}  ", " ".repeat(pad))));
                spans.push(Span::styled(
                    clip(detail, detail_room),
                    Style::new().fg(fixed::MUTED),
                ));
            }
            Line::from(spans)
        })
        .collect();

    lines.resize(target, Line::from(""));
    lines
}

fn name_spans(
    kind: CandidateKind,
    name: &str,
    hits: &[usize],
    is_dir: bool,
    selected: bool,
    accent: &Accent,
) -> Vec<Span<'static>> {
    if kind == CandidateKind::Command {
        return vec![Span::raw(" "), accent.span(&name[1..])];
    }
    if selected {
        return vec![accent.span(name)];
    }
    if hits.is_empty() {
        return vec![Span::raw(name.to_string())];
    }
    let chars: Vec<char> = name.chars().collect();
    let name_len = if is_dir {
        chars.len().saturating_sub(1)
    } else {
        chars.len()
    };
    let push_run = |spans: &mut Vec<Span<'static>>, run: String, hit: bool| {
        if !run.is_empty() {
            spans.push(if hit {
                accent.span(run)
            } else {
                Span::raw(run)
            });
        }
    };
    let mut spans = Vec::new();
    let mut run = String::new();
    let mut run_hit = false;
    for (i, &c) in chars.iter().enumerate() {
        let this_hit = i < name_len && hits.binary_search(&i).is_ok();
        if this_hit != run_hit {
            push_run(&mut spans, std::mem::take(&mut run), run_hit);
            run_hit = this_hit;
        }
        run.push(c);
    }
    push_run(&mut spans, run, run_hit);
    spans
}
