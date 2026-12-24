// The draw: the sequence, the run, the viewport start and the options, handed on as one view while rows are laid.

use ratatui::text::Line;

use super::super::local::content::Kind as BlockKind;
use super::super::local::sequence::Seq;
use super::super::product::{self, Opts, Phase, Shape};
use super::super::row::{Ink, Lead, Row};
use super::run::{Laid, Run, SegId};
use crate::ui::tui::theme::Accent;

// Where the screen starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Start {
    #[default]
    Latest,
    At(SegId, usize),
    Pin(usize),
}

// Outcome of probing a segment, slot head, or focus aim.
pub enum Probe<T> {
    Missing,
    Empty,
    Hit(T),
}

// What one laying pass works on.
pub struct Draw<'a> {
    pub seq: &'a mut Seq,
    pub run: &'a mut Run,
    pub start: &'a mut Start,
    pub opts: Opts<'a>,
    // Block ids the laying found missing: the caller asks for their rounds.
    pub missing: Vec<i64>,
}

fn with_gap(mut rows: Vec<Row>) -> Vec<Row> {
    if !rows.is_empty() {
        rows.push(Row::blank());
    }
    rows
}

fn mark() -> Row {
    Row::text(
        Lead::None,
        "…",
        Some(Ink::Fixed(crate::ui::tui::theme::fixed::SYSTEM)),
    )
}

impl Draw<'_> {
    // Build the product this position hands over, once per change.
    fn prepare(&mut self, num: i64) {
        if self.seq.product(num).is_some() {
            return;
        }
        let Some(block) = self.seq.block(num) else {
            return;
        };
        let paired = (block.kind == BlockKind::ToolRequest)
            .then(|| block.call_id.as_deref())
            .flatten()
            .and_then(|call| self.seq.halves(call)[1])
            .and_then(|other| self.seq.block(other));
        let phase = match self.seq.mark_of(block.id) {
            Some(mark) => Phase::Done(mark),
            None if self.seq.compacting
                && self.seq.running(num)
                && block.kind == BlockKind::Assistant =>
            {
                Phase::Running
            }
            None => Phase::Off,
        };
        let width = self.run.width();
        let product = product::of(block, paired, &self.opts, width, phase);
        if !product.is_empty() {
            self.seq.set_product(num, Some(product));
        }
    }

    // How many segments this position takes; `1` while its content is missing.
    fn count(&mut self, num: i64) -> usize {
        self.prepare(num);
        product::shape_of(self.seq.at(num), self.run.width()).count()
    }

    // Lay this segment and answer what it took.
    fn settle(&mut self, id: SegId) -> Probe<usize> {
        if let Some(laid) = self.run.laid(id) {
            return Probe::Hit(laid.rows.len());
        }
        self.prepare(id.num);
        let width = self.run.width();
        let rows = match product::shape_of(self.seq.at(id.num), width) {
            Shape::Fixed(rows) => (id.piece == 0).then(|| with_gap(rows.to_vec())),
            Shape::Rows(rows) => Some(with_gap(rows)),
            Shape::Segs(segs, thinking) => segs
                .get(id.piece)
                .map(|seg| with_gap(super::color::rows(seg, width, thinking))),
            Shape::Missing(block) => {
                self.missing.push(block);
                return Probe::Missing;
            }
            Shape::Dead => Some(Vec::new()),
        };
        let Some(rows) = rows.filter(|rows| !rows.is_empty()) else {
            return Probe::Empty;
        };
        let len = rows.len();
        self.run.insert(Laid { id, rows });
        Probe::Hit(len)
    }

    // The position's first row, laying whole pieces until one has rows.
    pub fn head(&mut self, num: i64) -> Probe<SegId> {
        for piece in 0..self.count(num) {
            let id = SegId { num, piece };
            match self.settle(id) {
                Probe::Empty => {}
                Probe::Hit(_) => return Probe::Hit(id),
                Probe::Missing => return Probe::Missing,
            }
        }
        Probe::Empty
    }

    // Walk from this segment in one direction to the first that takes any segment.
    fn seek(&mut self, mut num: i64, newer: bool) -> Option<SegId> {
        loop {
            let count = self.count(num);
            if count > 0 {
                return Some(SegId {
                    num,
                    piece: if newer { 0 } else { count - 1 },
                });
            }
            num = self.seq.step(num, !newer)?;
        }
    }

    // The neighbouring segment in one direction.
    fn step_seg(&mut self, id: SegId, newer: bool) -> Option<SegId> {
        if newer {
            if id.piece + 1 < self.count(id.num) {
                return Some(SegId {
                    num: id.num,
                    piece: id.piece + 1,
                });
            }
        } else if id.piece > 0 {
            return Some(SegId {
                num: id.num,
                piece: id.piece - 1,
            });
        }
        self.seek(self.seq.step(id.num, !newer)?, newer)
    }

    // The first segment from `id` in this direction that lays rows, that segment laid.
    fn first_laid(&mut self, mut cursor: Option<SegId>, newer: bool) -> Option<(SegId, usize)> {
        while let Some(id) = cursor {
            match self.settle(id) {
                Probe::Hit(0) | Probe::Empty => cursor = self.step_seg(id, newer),
                Probe::Hit(len) => return Some((id, len)),
                Probe::Missing => return Some((id, 0)),
            }
        }
        None
    }

    fn newest(&mut self) -> Option<SegId> {
        let num = self.seq.newest()?;
        self.seek(num, false)
    }

    // The place `rows` above this one; stops at the oldest content instead of padding above it.
    pub fn back(&mut self, mut id: SegId, mut row: usize, mut rows: usize) -> (SegId, usize) {
        while rows > 0 {
            if row > 0 {
                let take = row.min(rows);
                row -= take;
                rows -= take;
                continue;
            }
            let Some(prev) = self.step_seg(id, false) else {
                break;
            };
            match self.settle(prev) {
                Probe::Missing => return (prev, 0),
                Probe::Empty | Probe::Hit(0) => id = prev,
                Probe::Hit(len) if len > rows => return (prev, len - rows),
                Probe::Hit(len) => {
                    rows -= len;
                    id = prev;
                }
            }
        }
        (id, row)
    }

    // One screen: paint the rows and trim the run around the viewport.
    pub fn render(&mut self, height: usize, accent: Accent) -> Vec<Line<'static>> {
        let top = match *self.start {
            Start::Latest => {
                self.fill_tail(height);
                self.run.len().saturating_sub(height)
            }
            Start::Pin(at) if at >= self.run.pin_len() => {
                *self.start = Start::Latest;
                return self.render(height, accent);
            }
            Start::Pin(at) => self.run.body_len() + at,
            Start::At(id, row) => {
                let (rows, _) = self.fixed(id, row, height);
                let top = self.run.index_of(id, row).unwrap_or(0);
                self.run.trim(top, top + height);
                let mut lines: Vec<Line<'static>> =
                    rows.iter().map(|row| row.paint(accent)).collect();
                lines.resize_with(height, Line::default);
                return lines;
            }
        };
        let mut lines: Vec<Line<'static>> = self
            .run
            .rows(top, height)
            .into_iter()
            .map(|row| row.paint(accent))
            .collect();
        self.run.trim(top, top + height);
        lines.resize_with(height, Line::default);
        lines
    }

    // Move the start `count` rows; a move past the newest follows again.
    pub fn scroll(&mut self, height: usize, older: bool, count: usize) {
        let Some(mut at) = self.top(height) else {
            return;
        };
        let mut reached_end = false;
        for _ in 0..count.max(1) {
            if !older
                && matches!(at, Start::At(id, row) if self.fixed(id, row, height).1)
            {
                reached_end = true;
                break;
            }
            let moved = match at {
                Start::Pin(0) if older => self.pin_up(),
                Start::Pin(row) if older => Some(Start::Pin(row - 1)),
                Start::Pin(row) if row + 1 < self.run.pin_len() => Some(Start::Pin(row + 1)),
                Start::Pin(_) => {
                    reached_end = true;
                    None
                }
                Start::At(id, row) => match self.step(id, row, older) {
                    Some((next, at)) => Some(Start::At(next, at)),
                    None if !older && self.run.pin_len() > 0 => Some(Start::Pin(0)),
                    None => None,
                },
                Start::Latest => self
                    .seq
                    .newest()
                    .map(|num| Start::At(SegId { num, piece: 0 }, 0)),
            };
            match moved {
                Some(next) => at = next,
                None if !older => {
                    reached_end = true;
                    break;
                }
                None => break,
            }
        }
        *self.start = if reached_end
            || (!older
                && match at {
                    Start::Latest => true,
                    Start::Pin(row) => self.run.pin_len().saturating_sub(row) <= height,
                    Start::At(id, row) => self.fixed(id, row, height).1,
                })
        {
            Start::Latest
        } else {
            at
        };
    }

    // Where a focus would put the window, and what it still needs before landing.
    pub fn aim(&mut self, num: i64, focus_line: usize) -> Probe<(SegId, usize)> {
        match self.head(num) {
            Probe::Missing => Probe::Missing,
            Probe::Empty => Probe::Empty,
            Probe::Hit(id) => Probe::Hit(self.back(id, 0, focus_line)),
        }
    }

    // The position `rows` below the window top; the sight line's address.
    pub fn sight(&mut self, rows: usize) -> Option<i64> {
        let Start::At(mut id, mut row) = *self.start else {
            return None;
        };
        for _ in 0..rows {
            let Some((next, at)) = self.step(id, row, false) else {
                break;
            };
            id = next;
            row = at;
        }
        Some(id.num)
    }

    // Where a scroll starts from.
    fn top(&mut self, height: usize) -> Option<Start> {
        match *self.start {
            Start::Latest => {
                self.fill_tail(height);
                let index = self.run.len().saturating_sub(height);
                if index >= self.run.body_len() {
                    let pin = self.run.pin_len();
                    return Some(if pin == 0 {
                        Start::Latest
                    } else {
                        Start::Pin((index - self.run.body_len()).min(pin - 1))
                    });
                }
                self.run.at(index).map(|(id, row)| Start::At(id, row))
            }
            other => Some(other),
        }
    }

    // One fixed place: lay forward from it until the screen is full.
    fn fixed(&mut self, id: SegId, row: usize, height: usize) -> (Vec<Row>, bool) {
        let mut rows: Vec<Row> = Vec::with_capacity(height);
        let mut cursor = Some(id);
        let mut skip = row;
        while let Some(seg) = cursor {
            if rows.len() >= height {
                break;
            }
            match self.settle(seg) {
                Probe::Hit(len) => {
                    let Some(laid) = self.run.laid(seg) else {
                        break;
                    };
                    let from = skip.min(len);
                    let take = (height - rows.len()).min(len - from);
                    rows.extend_from_slice(&laid.rows[from..from + take]);
                    if from + take < len {
                        return (rows, false);
                    }
                }
                Probe::Empty => {}
                Probe::Missing => {
                    rows.push(mark());
                }
            }
            cursor = self.step_seg(seg, true);
            skip = 0;
        }
        let mut at_pin = 0usize;
        while rows.len() < height && at_pin < self.run.pin_len() {
            rows.push(self.run.pin_row(at_pin).cloned().unwrap_or_default());
            at_pin += 1;
        }
        (rows, cursor.is_none() && at_pin == self.run.pin_len())
    }

    // The rows a screen needs, laid towards the old side.
    fn fill_tail(&mut self, height: usize) {
        let mut need = height.saturating_sub(self.run.pin_len());
        if need == 0 {
            return;
        }
        let Some(mut id) = self.newest() else {
            return;
        };
        loop {
            if let Probe::Hit(rows) = self.settle(id) {
                need = need.saturating_sub(rows);
            }
            if need == 0 {
                return;
            }
            let Some(prev) = self.step_seg(id, false) else {
                return;
            };
            id = prev;
        }
    }

    fn pin_up(&mut self) -> Option<Start> {
        let newest = self.newest()?;
        match self.settle(newest) {
            Probe::Hit(len) if len > 0 => Some(Start::At(newest, len - 1)),
            _ => None,
        }
    }

    // One row in one direction, laying whatever the move needs.
    fn step(&mut self, id: SegId, row: usize, older: bool) -> Option<(SegId, usize)> {
        if !older {
            let rows = match self.settle(id) {
                Probe::Hit(rows) => rows,
                Probe::Empty => 0,
                Probe::Missing => 1,
            };
            if row + 1 < rows {
                return Some((id, row + 1));
            }
            let next = self.step_seg(id, true);
            return self.first_laid(next, true).map(|(next, _)| (next, 0));
        }
        if row > 0 {
            return Some((id, row - 1));
        }
        let prev = self.step_seg(id, false);
        self.first_laid(prev, false)
            .map(|(prev, len)| (prev, len.saturating_sub(1)))
    }
}
