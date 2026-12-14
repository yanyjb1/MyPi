// Input zone rendering: the statusline is the top edge, body rows wear `| .. |`, and the last visible row runs into the bottom edge.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::ui::tui::text;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::main::geometry;

#[derive(Debug, Clone)]
pub struct InputView {
    pub lines: Vec<Line<'static>>,
    pub cursor_row: usize,
    pub cursor_col: usize,
}

pub struct Spec<'a> {
    pub status_line: Line<'static>,
    pub wrapped: &'a text::Wrapped,
    pub starts: usize,
    pub container_rows: usize,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub term_w: u16,
}

pub fn render(spec: &Spec<'_>, accent: &Accent) -> InputView {
    let w = spec.term_w as usize;
    debug_assert_eq!(
        spec.status_line
            .spans
            .iter()
            .map(|s| text::display_width(&s.content))
            .sum::<usize>(),
        w,
        "statusline must be exactly {w} cells"
    );

    let wrapped = spec.wrapped;
    let n = wrapped.len();
    let starts = spec.starts.min(n.saturating_sub(1));
    let body_rows = spec.container_rows.saturating_sub(2);

    let mut lines = Vec::with_capacity(spec.container_rows);
    lines.push(spec.status_line.clone());

    if n == 0 {
        lines.push(framed_line("", w, "+-", "-+", accent));
        return InputView {
            lines,
            cursor_row: 1,
            cursor_col: 2,
        };
    }

    let bottom_row = (starts + body_rows).min(n - 1);
    for line in &wrapped.lines[starts..bottom_row] {
        lines.push(framed_line(line, w, "| ", " |", accent));
    }
    lines.push(framed_line(
        &wrapped.lines[bottom_row],
        w,
        "+-",
        "-+",
        accent,
    ));

    InputView {
        lines,
        cursor_row: 1 + spec.cursor_row.saturating_sub(starts),
        cursor_col: 2 + spec.cursor_col,
    }
}

fn framed_line(
    content: &str,
    w: usize,
    left: &'static str,
    right: &'static str,
    accent: &Accent,
) -> Line<'static> {
    let inner = geometry::inner_width(w as u16);
    let (seg, seg_w) = text::take_width(content, inner);
    let pad = inner.saturating_sub(seg_w);
    Line::from(vec![
        accent.span(left),
        Span::styled(seg, Style::new()),
        Span::styled(" ".repeat(pad), Style::new()),
        accent.span(right),
    ])
}
