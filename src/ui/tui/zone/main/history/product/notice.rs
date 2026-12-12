//! A notice row: a colored left bar, a level badge, and wrapped text on a transparent background.

use ratatui::style::Color;

use crate::ui::tui::text::{display_width, glyphs as g};
use crate::ui::tui::theme::fixed;
use crate::ui::tui::zone::main::history::local::slot::Level;
use crate::ui::tui::zone::main::history::product::fold;
use crate::ui::tui::zone::main::history::row::{Ink, Lead, Row, Run, split};

pub(crate) const GUTTER: &str = "▌ ";
pub(crate) const GUTTER_COLS: usize = 2;

struct StyleSpec {
    badge: &'static str,
    accent: Ink,
    text: Color,
}

fn spec(level: Level) -> StyleSpec {
    match level {
        Level::Info => StyleSpec {
            badge: g::INFO,
            accent: Ink::Fixed(fixed::NOTICE_EDGE_INFO),
            text: fixed::SYSTEM,
        },
        Level::Warn => StyleSpec {
            badge: g::WARN,
            accent: Ink::Fixed(fixed::WARN),
            text: fixed::WARN,
        },
        Level::Error => StyleSpec {
            badge: g::ERR,
            accent: Ink::Fixed(fixed::ERR),
            text: fixed::ERROR_TEXT,
        },
    }
}

/// One notice: left bar + badge on the first line, wrapped cleanly on a transparent background.
pub(crate) fn rows(text: &str, level: Level, width: usize) -> Vec<Row> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let s = spec(level);
    let badge_cols = display_width(s.badge) + 1;
    let avail = width.saturating_sub(GUTTER_COLS + badge_cols).max(1);
    let indent = " ".repeat(badge_cols);

    let mut out = Vec::new();
    let mut first_row = true;

    for part in text.split('\n') {
        let base = [Run::fixed(part, s.text)];
        let wrapped = split(&base, &fold::breaks(part, avail), Lead::None);
        for chunk in wrapped {
            let mut row = Row::new(Lead::None);
            row.push(Run::with(GUTTER, Some(s.accent), Default::default()));
            if first_row {
                row.push(
                    Run::with(format!("{} ", s.badge), Some(s.accent), Default::default()).bold(),
                );
                first_row = false;
            } else {
                row.push(Run::plain(indent.clone()));
            }
            for run in chunk.runs {
                row.push(run);
            }
            out.push(row);
        }
    }
    out
}

pub(crate) fn gutter(accent: Ink, fill: Ink, width: usize) -> Row {
    let mut row = Row::new(Lead::None);
    row.push(Run::with(GUTTER, Some(accent), Default::default()).fill(fill));
    pad(&mut row, width, fill);
    row
}

pub(crate) fn pad(row: &mut Row, width: usize, fill: Ink) {
    let used: usize = row.runs.iter().map(Run::width).sum();
    if used < width {
        row.push(Run::plain(" ".repeat(width - used)).fill(fill));
    }
}
