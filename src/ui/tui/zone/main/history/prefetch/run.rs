// The run: one contiguous stretch of laid segments, whole segments in and out.

use std::collections::VecDeque;

use super::super::row::Row;

// A segment's name: the slot it hangs on, and which segment of that slot it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SegId {
    pub num: i64,
    pub piece: usize,
}

// One segment's rows, the gap after it included.
#[derive(Debug, Clone)]
pub struct Laid {
    pub id: SegId,
    pub rows: Vec<Row>,
}

// The run of laid segments, and the width it was laid at.
#[derive(Default)]
pub struct Run {
    segs: VecDeque<Laid>,
    // The rows pinned under the newest segment: rebuilt every draw, never cached.
    pin: Vec<Row>,
    width: usize,
}

impl Run {
    // The width moved: every laid row goes, and the answer says whether it did.
    pub fn set_width(&mut self, width: usize) -> bool {
        if self.width == width {
            return false;
        }
        self.segs.clear();
        self.width = width;
        true
    }

    pub fn width(&self) -> usize {
        self.width.max(1)
    }

    pub fn clear(&mut self) {
        self.segs.clear();
    }

    // Rows in the run; a gap row is one of them.
    pub fn len(&self) -> usize {
        self.body_len() + self.pin.len()
    }

    // Rows the segments take, the pin excluded.
    pub fn body_len(&self) -> usize {
        self.segs.iter().map(|laid| laid.rows.len()).sum()
    }

    pub fn pin_len(&self) -> usize {
        self.pin.len()
    }

    pub fn pin_row(&self, at: usize) -> Option<&Row> {
        self.pin.get(at)
    }

    // Replace the pinned rows under the newest segment.
    pub fn set_pin(&mut self, rows: Vec<Row>) {
        self.pin = rows;
    }

    // The `count` rows starting at `top`, in order; contiguous across segments and into the pin.
    pub fn rows(&self, top: usize, count: usize) -> Vec<&Row> {
        let mut out = Vec::with_capacity(count);
        let mut skip = top;
        for laid in &self.segs {
            if skip >= laid.rows.len() {
                skip -= laid.rows.len();
                continue;
            }
            let take = (laid.rows.len() - skip).min(count - out.len());
            out.extend(&laid.rows[skip..skip + take]);
            skip = 0;
            if out.len() == count {
                return out;
            }
        }
        let room = count - out.len();
        if let Some(tail) = self
            .pin
            .get(skip..skip + room.min(self.pin.len().saturating_sub(skip)))
        {
            out.extend(tail);
        }
        out
    }

    // Whether this position still has rows in the run.
    pub fn holds(&self, num: i64) -> bool {
        self.segs.iter().any(|laid| laid.id.num == num)
    }

    // The run row this place names, when the segment is laid.
    pub fn index_of(&self, id: SegId, row: usize) -> Option<usize> {
        let mut at = 0usize;
        for laid in &self.segs {
            if laid.id == id {
                return Some(at + row.min(laid.rows.len().saturating_sub(1)));
            }
            at += laid.rows.len();
        }
        None
    }

    // The place a run row names.
    pub fn at(&self, index: usize) -> Option<(SegId, usize)> {
        let mut at = 0usize;
        for laid in &self.segs {
            let end = at + laid.rows.len();
            if index < end {
                return Some((laid.id, index - at));
            }
            at = end;
        }
        None
    }

    // One position's rows go, wherever they sit: its content changed.
    pub fn forget(&mut self, num: i64) {
        self.segs.retain(|laid| laid.id.num != num);
    }

    // This position's pieces from `from` on go: only its tail changed.
    pub fn forget_pieces(&mut self, num: i64, from: usize) {
        self.segs
            .retain(|laid| !(laid.id.num == num && laid.id.piece >= from));
    }

    // Keep the rows between these two run rows, plus one segment of slack on each side.
    pub fn trim(&mut self, from: usize, to: usize) {
        let segs = &mut self.segs;
        if segs.is_empty() {
            return;
        }
        let mut base = 0usize;
        let mut drop_front = 0usize;
        let mut keep = segs.len();
        for (at, laid) in segs.iter().enumerate() {
            let end = base + laid.rows.len();
            if end <= from {
                drop_front = at + 1;
            }
            if base >= to {
                keep = at.max(drop_front);
                break;
            }
            base = end;
        }
        for _ in 0..drop_front {
            segs.pop_front();
        }
        let keep = keep.saturating_sub(drop_front);
        while segs.len() > keep {
            segs.pop_back();
        }
    }

    // The rows of one laid segment.
    pub fn laid(&self, id: SegId) -> Option<&Laid> {
        self.segs.iter().find(|laid| laid.id == id)
    }

    // The oldest and newest positions this run still holds rows for.
    pub fn reach(&self) -> Option<(i64, i64)> {
        let mut reach: Option<(i64, i64)> = None;
        for laid in &self.segs {
            let num = laid.id.num;
            reach = Some(match reach {
                Some((far, near)) => (far.min(num), near.max(num)),
                None => (num, num),
            });
        }
        reach
    }

    // Insert one laid segment in place: the run keeps slot order, pieces in order.
    pub fn insert(&mut self, laid: Laid) {
        let at = self
            .segs
            .iter()
            .position(|other| (other.id.num, other.id.piece) > (laid.id.num, laid.id.piece))
            .unwrap_or(self.segs.len());
        self.segs.insert(at, laid);
    }
}
