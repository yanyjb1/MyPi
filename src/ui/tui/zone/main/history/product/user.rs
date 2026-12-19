// A user message: a bar on the left, the body on a filled band.

use ratatui::style::Color;

use super::notice;
use crate::ui::tui::text::{display_width, take_width};
use crate::ui::tui::theme::fixed;
use crate::ui::tui::zone::main::history::local::content::Block;
use crate::ui::tui::zone::main::history::markdown;
use crate::ui::tui::zone::main::history::row::{Ink, Lead, Row, Run};

// One message's rows: a top bar, the body, a bottom bar.
pub(crate) fn rows(block: &Block, width: usize) -> Vec<Row> {
    let text = block.body();
    let bare = text.trim().is_empty()
        && block.prefix.as_deref().is_none_or(|s| s.trim().is_empty())
        && block.suffix.as_deref().is_none_or(|s| s.trim().is_empty());
    if bare {
        return Vec::new();
    }
    let fill = Ink::Fixed(fixed::USER_BG);
    let avail = width.saturating_sub(notice::GUTTER_COLS);
    let body_ink = if fixed::USER_TEXT == Color::Reset {
        Color::White
    } else {
        fixed::USER_TEXT
    };
    let mut out = vec![notice::gutter(Ink::Accent, fill, width)];
    if let Some(prefix) = first_line_preview(block.prefix.as_deref(), avail) {
        out.push(band_row(prefix, fixed::DIM, fill, width));
    }
    for row in markdown::body(text, avail) {
        let joined: String = row.runs.iter().map(|run| run.text.as_str()).collect();
        out.push(band_row(joined, body_ink, fill, width));
    }
    if let Some(suffix) = first_line_preview(block.suffix.as_deref(), avail) {
        out.push(band_row(suffix, fixed::DIM, fill, width));
    }
    out.push(notice::gutter(Ink::Accent, fill, width));
    out
}

// First non-empty line of a prefix/suffix, clipped to `max_cols` with an ellipsis when truncated or multi-line.
fn first_line_preview(raw: Option<&str>, max_cols: usize) -> Option<String> {
    let mut non_empty = raw?.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = non_empty.next()?;
    let has_more = non_empty.next().is_some();
    if max_cols == 0 {
        return Some(String::new());
    }
    if !has_more && display_width(first) <= max_cols {
        return Some(first.to_string());
    }
    let (kept, _) = take_width(first, max_cols.saturating_sub(1));
    Some(format!("{kept}…"))
}

fn band_row(text: String, ink: Color, fill: Ink, width: usize) -> Row {
    let mut row = Row::of(
        Lead::None,
        vec![
            Run::accent(notice::GUTTER).fill(fill),
            Run::fixed(text, ink).fill(fill),
        ],
    );
    row.pad_to(width, fill);
    row
}
