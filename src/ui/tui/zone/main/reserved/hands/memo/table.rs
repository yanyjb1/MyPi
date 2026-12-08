// The memo table: what each face looks like at a width, and the note row under it.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::ui::tui::lang::Lang;
use crate::ui::tui::text::display_width;
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::main::reserved::hand::window_start;

use super::super::render::{self, Align, Grid};
use super::intake::{Face, MemoHand};

// The scope column: `current` and `global` are both seven cells.
const SCOPE: usize = 7;

const NAME_MIN: usize = 4;
const NAME_MAX: usize = 24;

// The block hugs the content, capped at two thirds of the terminal, then centered.
fn frame(width: usize, natural: usize) -> (usize, usize) {
    let placed = render::block(Align::Center, width, natural.min(width * 2 / 3));
    (placed.width, placed.lead)
}

// The first line of one text, which is what a row shows.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

// The widest line of one text.
fn widest(text: &str) -> usize {
    text.lines().map(display_width).max().unwrap_or(0)
}

impl MemoHand {
    // The whole strip: the face's body, padded, then the note row.
    pub(super) fn render(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>> {
        let body = usize::from(rows).saturating_sub(1);
        let mut out = match self.face {
            Face::List => self.list_body(width, body, accent),
            Face::History { .. } => self.history(width, body, accent),
            Face::Read { .. } => self.read_face(width, body, accent),
        };
        out.resize(body, Line::default());
        out.push(self.note_row(width, accent));
        out
    }

    // The list face: a head row, then one row per name.
    fn list_body(&self, width: u16, rows: usize, accent: &Accent) -> Vec<Line<'static>> {
        if !self.known {
            return Vec::new();
        }
        let width = usize::from(width);
        let name_nat = self
            .items
            .iter()
            .map(|item| display_width(&item.name))
            .max()
            .unwrap_or(NAME_MIN)
            .clamp(NAME_MIN, NAME_MAX);
        let content_nat = self
            .items
            .iter()
            .map(|item| display_width(first_line(&item.content)))
            .max()
            .unwrap_or(0)
            .max(display_width("content"));
        let natural = SCOPE + name_nat + 2 + content_nat;
        let (block, lead) = frame(width, natural);
        if block < SCOPE + NAME_MIN + 3 {
            let word = match self.lang {
                Lang::En => "window too narrow",
                Lang::Zh => "窗口太窄",
            };
            return vec![Line::from(render::clip(word, width))];
        }
        let name_w = name_nat.min(block.saturating_sub(SCOPE + 3));
        let rest = block.saturating_sub(SCOPE + name_w + 2);
        let widths = [SCOPE, name_w, rest];
        let right = render::left(&widths);
        let grid = Grid {
            widths: &widths,
            right: &right,
            gap: 1,
            lead,
        };
        let head = grid.head(&[
            "scope".to_string(),
            "name".to_string(),
            "content".to_string(),
        ]);
        let mut out = vec![head];
        if self.items.is_empty() {
            let word = match self.lang {
                Lang::En => "no memos",
                Lang::Zh => "没有备忘录",
            };
            out.push(Line::from(Span::styled(
                format!("{}{word}", " ".repeat(lead)),
                Style::new().fg(fixed::MUTED),
            )));
            return out;
        }
        let visible = rows.saturating_sub(1).max(1);
        let start = window_start(self.items.len(), visible, self.selected);
        for (at, item) in self.items.iter().enumerate().skip(start).take(visible) {
            let cells = [
                item.scope.as_str().to_string(),
                item.name.clone(),
                first_line(&item.content).to_string(),
            ];
            out.push(grid.row(&cells, at == self.selected, accent));
        }
        out
    }

    // The history face: the name, then one row per version, newest on top.
    fn history(&self, width: u16, rows: usize, accent: &Accent) -> Vec<Line<'static>> {
        let width = usize::from(width);
        let Face::History {
            scope,
            name,
            versions,
            selected,
            loaded,
        } = &self.face
        else {
            return Vec::new();
        };
        let head = match self.lang {
            Lang::En => format!("{}/{} · {} versions", scope.as_str(), name, versions.len()),
            Lang::Zh => format!("{}/{} · {} 版", scope.as_str(), name, versions.len()),
        };
        let stamp_nat = versions
            .iter()
            .filter_map(|version| version.ts.as_deref())
            .map(display_width)
            .max()
            .unwrap_or(0);
        let content_nat = versions
            .iter()
            .map(|version| widest(first_line(&version.content)))
            .max()
            .unwrap_or(0);
        let natural = (stamp_nat + 1 + content_nat).max(display_width(&head));
        let (block, lead) = frame(width, natural);
        let mut out = vec![Line::from(Span::styled(
            format!("{}{}", " ".repeat(lead), render::clip(&head, block)),
            Style::new().fg(fixed::MUTED),
        ))];
        if !*loaded {
            return out;
        }
        let stamp_w = stamp_nat.min(block.saturating_sub(1) / 2);
        let rest = block.saturating_sub(stamp_w + 1);
        let widths = [stamp_w, rest];
        let right = render::left(&widths);
        let grid = Grid {
            widths: &widths,
            right: &right,
            gap: 1,
            lead,
        };
        let visible = rows.saturating_sub(1).max(1);
        let start = window_start(versions.len(), visible, *selected);
        for at in start..start + visible {
            let Some(index) = versions.len().checked_sub(1 + at) else {
                break;
            };
            let version = &versions[index];
            let stamp = version.ts.clone().unwrap_or_else(|| " ".repeat(stamp_w));
            let cells = [stamp, first_line(&version.content).to_string()];
            out.push(grid.row(&cells, at == *selected, accent));
        }
        out
    }

    // The read face: one version whole, every line wrapped to the panel.
    fn read_face(&self, width: u16, rows: usize, accent: &Accent) -> Vec<Line<'static>> {
        let Face::Read {
            scope,
            name,
            versions,
            selected,
            row,
        } = &self.face
        else {
            return Vec::new();
        };
        let Some(version) = versions.iter().rev().nth(*selected) else {
            return Vec::new();
        };
        let head = match &version.ts {
            Some(ts) => format!("{}/{} · {ts}", scope.as_str(), name),
            None => format!("{}/{}", scope.as_str(), name),
        };
        let natural = widest(&version.content).max(display_width(&head));
        let width = usize::from(width);
        let (block, lead) = frame(width, natural);
        let lead = " ".repeat(lead);
        let mut out = vec![Line::from(Span::styled(
            format!("{lead}{}", render::clip(&head, block)),
            Style::new().fg(fixed::MUTED),
        ))];
        let visible = rows.saturating_sub(1).max(1);
        let mut visual: Vec<(usize, String)> = Vec::new();
        for (at, line) in version.content.lines().enumerate() {
            if line.is_empty() {
                visual.push((at, String::new()));
            } else {
                for piece in render::wrap(line, block) {
                    visual.push((at, piece));
                }
            }
        }
        let start = visual.iter().position(|(at, _)| at == row).unwrap_or(0);
        for (at, text) in visual.into_iter().skip(start).take(visible) {
            let line = format!("{lead}{text}");
            out.push(match at == *row {
                true => Line::from(accent.span(line)),
                false => Line::from(Span::raw(line)),
            });
        }
        out
    }

    // The note row: centered on the strip, blank when there is none.
    fn note_row(&self, width: u16, accent: &Accent) -> Line<'static> {
        let Some(text) = self.note.as_ref() else {
            return Line::default();
        };
        let width = usize::from(width);
        let text = render::clip(text, width);
        let pad = width.saturating_sub(display_width(&text)) / 2;
        Line::from(accent.span(format!("{}{text}", " ".repeat(pad))))
    }
}
