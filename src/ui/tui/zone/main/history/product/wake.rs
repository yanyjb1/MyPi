// The wake block: a dark mint-tinted ribbon with an OK left bar, one release line and any further lines under it.

use ratatui::style::Color;

use crate::ui::tui::text::display_width;
use crate::ui::tui::theme::fixed;
use crate::ui::tui::zone::main::history::product::{fold, notice};
use crate::ui::tui::zone::main::history::row::{Ink, Lead, Row, Run, split};

const BADGE: &str = "[wake] ";
const TITLE: &str = "Kairos-Release";

// One wake: dark mint-tinted band with a left bar, top/bottom padding, and wrapped lines.
pub(crate) fn rows(text: &str, width: usize) -> Vec<Row> {
    let edge = Ink::Fixed(fixed::OK);
    let bg = Ink::Fixed(fixed::WAKE_BG);
    let badge_cols = display_width(BADGE);
    let head_prefix_cols = badge_cols + display_width(TITLE) + 2;
    let body_indent = " ".repeat(badge_cols);

    let mut lines = text.lines();
    let head = lines.next().unwrap_or_default();
    let mut out = vec![notice::gutter(edge, bg, width)];

    let mut push_wrapped = |line: &str, avail: usize, mut with_head: bool| {
        let base = [Run::fixed(line, fixed::MUTED).fill(bg)];
        for chunk in split(&base, &fold::breaks(line, avail), Lead::None) {
            let mut row = Row::line(vec![
                Run::with(notice::GUTTER, Some(edge), Default::default()).fill(bg),
            ]);
            if with_head {
                row.push(Run::fixed(BADGE, fixed::OK).bold().fill(bg));
                row.push(Run::fixed(TITLE, Color::White).bold().fill(bg));
                row.push(Run::fixed(": ", fixed::MUTED).fill(bg));
                with_head = false;
            } else {
                row.push(Run::plain(body_indent.clone()).fill(bg));
            }
            row.runs.extend(chunk.runs);
            row.pad_to(width, bg);
            out.push(row);
        }
    };

    push_wrapped(
        head,
        width
            .saturating_sub(notice::GUTTER_COLS + head_prefix_cols)
            .max(1),
        true,
    );
    let body_avail = width
        .saturating_sub(notice::GUTTER_COLS + badge_cols)
        .max(1);
    for line in lines {
        push_wrapped(line, body_avail, false);
    }

    out.push(notice::gutter(edge, bg, width));
    out
}
