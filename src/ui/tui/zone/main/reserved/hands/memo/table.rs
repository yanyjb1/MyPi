// The memo table: what each face looks like at a width, and the note row under it.

use ratatui::text::{Line, Span};

use super::super::render::{self, Align, Grid, muted};
use super::intake::{Face, MemoHand};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::text::display_width;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::main::reserved::hand::window_start;

const SCOPE: usize = 7;
const NAME_MIN: usize = 4;
const NAME_MAX: usize = 24;

fn frame(width: usize, natural: usize) -> (usize, usize) {
    let placed = render::block(Align::Center, width, natural.min(width * 2 / 3));
    (placed.width, placed.lead)
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

fn widest(text: &str) -> usize {
    text.lines().map(display_width).max().unwrap_or(0)
}

impl MemoHand {
    pub(super) fn render(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>> {
        let body = usize::from(rows).saturating_sub(1);
        let mut out = match &self.face {
            Face::List => self.list_body(width, body, accent),
            Face::History { view, loaded } => self.history(view, *loaded, width, body, accent),
            Face::Read { view, row } => self.read_face(view, *row, width, body, accent),
        };
        out.resize(body, Line::default());
        out.push(self.note_row(width, accent));
        out
    }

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
        let (block, lead) = frame(width, SCOPE + name_nat + 2 + content_nat);
        if block < SCOPE + NAME_MIN + 3 {
            let word = match self.lang {
                Lang::En => "window too narrow",
                Lang::Zh => "窗口太窄",
            };
            return vec![Line::from(render::clip(word, width))];
        }
        let name_w = name_nat.min(block.saturating_sub(SCOPE + 3));
        let widths = [SCOPE, name_w, block.saturating_sub(SCOPE + name_w + 2)];
        let grid = Grid {
            widths: &widths,
            right: &[false; 3],
            gap: 1,
            lead,
        };
        let mut out = vec![grid.head(&[
            "scope".to_string(),
            "name".to_string(),
            "content".to_string(),
        ])];
        if self.items.is_empty() {
            let word = match self.lang {
                Lang::En => "no memos",
                Lang::Zh => "没有备忘录",
            };
            out.push(muted(format!("{}{word}", " ".repeat(lead))));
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

    fn history(
        &self,
        view: &super::intake::View,
        loaded: bool,
        width: u16,
        rows: usize,
        accent: &Accent,
    ) -> Vec<Line<'static>> {
        let width = usize::from(width);
        let head = match self.lang {
            Lang::En => format!(
                "{}/{} · {} versions",
                view.scope.as_str(),
                view.name,
                view.versions.len()
            ),
            Lang::Zh => format!(
                "{}/{} · {} 版",
                view.scope.as_str(),
                view.name,
                view.versions.len()
            ),
        };
        let stamp_nat = view
            .versions
            .iter()
            .filter_map(|v| v.ts.as_deref())
            .map(display_width)
            .max()
            .unwrap_or(0);
        let content_nat = view
            .versions
            .iter()
            .map(|v| widest(first_line(&v.content)))
            .max()
            .unwrap_or(0);
        let (block, lead) = frame(
            width,
            (stamp_nat + 1 + content_nat).max(display_width(&head)),
        );
        let mut out = vec![muted(format!(
            "{}{}",
            " ".repeat(lead),
            render::clip(&head, block)
        ))];
        if !loaded {
            return out;
        }
        let stamp_w = stamp_nat.min(block.saturating_sub(1) / 2);
        let widths = [stamp_w, block.saturating_sub(stamp_w + 1)];
        let grid = Grid {
            widths: &widths,
            right: &[false; 2],
            gap: 1,
            lead,
        };
        let visible = rows.saturating_sub(1).max(1);
        let start = window_start(view.versions.len(), visible, view.selected);
        for at in start..start + visible {
            let Some(index) = view.versions.len().checked_sub(1 + at) else {
                break;
            };
            let version = &view.versions[index];
            let stamp = version.ts.clone().unwrap_or_else(|| " ".repeat(stamp_w));
            let cells = [stamp, first_line(&version.content).to_string()];
            out.push(grid.row(&cells, at == view.selected, accent));
        }
        out
    }

    fn read_face(
        &self,
        view: &super::intake::View,
        row: usize,
        width: u16,
        rows: usize,
        accent: &Accent,
    ) -> Vec<Line<'static>> {
        let Some(version) = view.current() else {
            return Vec::new();
        };
        let head = match &version.ts {
            Some(ts) => format!("{}/{} · {ts}", view.scope.as_str(), view.name),
            None => format!("{}/{}", view.scope.as_str(), view.name),
        };
        let (block, lead) = frame(
            usize::from(width),
            widest(&version.content).max(display_width(&head)),
        );
        let lead = " ".repeat(lead);
        let mut out = vec![muted(format!("{lead}{}", render::clip(&head, block)))];
        let visible = rows.saturating_sub(1).max(1);
        let mut visual: Vec<(usize, String)> = Vec::new();
        for (at, line) in version.content.lines().enumerate() {
            if line.is_empty() {
                visual.push((at, String::new()));
            } else {
                visual.extend(render::wrap(line, block).into_iter().map(|p| (at, p)));
            }
        }
        let start = visual.iter().position(|(at, _)| *at == row).unwrap_or(0);
        for (at, text) in visual.into_iter().skip(start).take(visible) {
            let line = format!("{lead}{text}");
            out.push(if at == row {
                Line::from(accent.span(line))
            } else {
                Line::from(Span::raw(line))
            });
        }
        out
    }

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
