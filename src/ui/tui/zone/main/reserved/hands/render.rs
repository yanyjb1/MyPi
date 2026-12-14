// Rendering shared by the panels: one cell's text, a grid row, and where a block sits in the strip.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::ui::tui::text::{display_width, take_width};
use crate::ui::tui::theme::{Accent, fixed};

// The alignment a panel's config names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

impl Align {
    // The config's spelling; anything else leaves the choice alone.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "left" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

// One placed block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub width: usize,
    pub lead: usize,
}

// Place a block of `natural` cells in `width`, hugging the natural width.
pub(super) fn block(align: Align, width: usize, natural: usize) -> Block {
    let width = width.max(1);
    let block = natural.min(width);
    let lead = match align {
        Align::Left => 0,
        Align::Center => (width - block) / 2,
        Align::Right => width - block,
    };
    Block { width: block, lead }
}

// The columns one table draws: their widths, their alignment, the gap, and where the block sits.
pub(super) struct Grid<'a> {
    pub widths: &'a [usize],
    pub right: &'a [bool],
    pub gap: usize,
    pub lead: usize,
}

impl Grid<'_> {
    // The head row, muted.
    pub(super) fn head(&self, cells: &[String]) -> Line<'static> {
        muted(self.line(cells))
    }

    // One data row, accented while the cursor sits on it.
    pub(super) fn row(&self, cells: &[String], selected: bool, accent: &Accent) -> Line<'static> {
        let text = self.line(cells);
        if selected {
            Line::from(accent.span(text))
        } else {
            Line::from(Span::raw(text))
        }
    }

    fn line(&self, cells: &[String]) -> String {
        let mut out = " ".repeat(self.lead);
        for (i, cell) in cells.iter().enumerate() {
            if i > 0 {
                out.push_str(&" ".repeat(self.gap));
            }
            let w = self.widths.get(i).copied().unwrap_or(0);
            let r = self.right.get(i).copied().unwrap_or(false);
            out.push_str(&pad(cell, w, r));
        }
        out
    }
}

pub(super) fn muted(text: impl Into<String>) -> Line<'static> {
    Line::from(Span::styled(text.into(), Style::new().fg(fixed::MUTED)))
}

// Cut to `w` cells, marking the cut when it does not fit.
pub(super) fn clip(text: &str, w: usize) -> String {
    if display_width(text) <= w {
        return text.to_string();
    }
    if w == 0 {
        return String::new();
    }
    let (mut cut, _) = take_width(text, w.saturating_sub(1));
    cut.push('…');
    cut
}

// Pad a clipped cell to `w` cells, left- or right-aligned.
fn pad(text: &str, w: usize, right: bool) -> String {
    let out = clip(text, w);
    let spaces = " ".repeat(w.saturating_sub(display_width(&out)));
    if right {
        format!("{spaces}{out}")
    } else {
        format!("{out}{spaces}")
    }
}

// One logical line, wrapped to `w` cells.
pub(super) fn wrap(text: &str, w: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() && w > 0 {
        let (head, used) = take_width(rest, w);
        if used == 0 {
            out.push(rest.to_string());
            break;
        }
        rest = &rest[head.len()..];
        out.push(head);
    }
    out
}
