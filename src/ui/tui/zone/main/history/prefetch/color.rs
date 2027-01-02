// Coloring: a segment's rows at a width, spans and all; a segment is colored whole so spans survive line breaks.

use ratatui::style::Modifier;

use crate::ui::tui::theme::fixed;
use crate::ui::tui::zone::main::history::markdown;
use crate::ui::tui::zone::main::history::product::segment::{Kind, Segment};
use crate::ui::tui::zone::main::history::product::table;
use crate::ui::tui::zone::main::history::row::{self, Ink, Lead, Row};

// One segment's rows at this width. `thinking` is a text block's chain styling.
pub fn rows(seg: &Segment, width: usize, thinking: bool) -> Vec<Row> {
    rows_grouped(seg, width, thinking)
        .into_iter()
        .flatten()
        .collect()
}

// The same rows, grouped by the source line each came from; a table has no source line per row so it is one group.
pub fn rows_grouped(seg: &Segment, width: usize, thinking: bool) -> Vec<Vec<Row>> {
    match seg.kind {
        Kind::Table => vec![table::rows(seg, width)],
        Kind::Code => seg
            .source()
            .strip_suffix('\n')
            .unwrap_or(seg.source())
            .split('\n')
            .enumerate()
            .map(|(at, line)| {
                row::wrap(
                    Row::of(Lead::First, seg.spans.paint(line, seg.first + at)),
                    width,
                )
            })
            .collect(),
        _ => seg
            .source()
            .lines()
            .map(|line| {
                let mut runs = markdown::rows(line)
                    .pop()
                    .map(|row| row.runs)
                    .unwrap_or_default();
                if thinking {
                    for run in &mut runs {
                        run.ink = Some(Ink::Fixed(fixed::THINKING));
                        run.attrs |= Modifier::ITALIC;
                    }
                }
                row::wrap(Row::of(Lead::First, runs), width)
            })
            .collect(),
    }
}
