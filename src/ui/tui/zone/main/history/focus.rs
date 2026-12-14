// Aiming the window at a block: resolve the target, wait for its content, land.

use super::local::slot::SlotKind;
use super::prefetch::{Probe, Start};
use super::zone::HistoryZone;

// What a caller asks the window to point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Block(i64),
    Round(i64),
    Running,
}

// The pending focus: resolved again whenever content or structure lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Block { id: i64, newer: bool },
    Round(i64),
    Position { num: i64, newer: bool },
    Running,
}

// One candidate's outcome.
enum Step {
    Land,
    Wait,
    Skip,
}

impl HistoryZone {
    // Point the window at a target: the block's content and the rows above it must be in hand before it moves.
    pub fn focus(&mut self, target: Focus) {
        self.aim_at(match target {
            Focus::Block(id) => Target::Block { id, newer: false },
            Focus::Round(turn) => Target::Round(turn),
            Focus::Running => Target::Running,
        });
    }

    pub(super) fn aim_at(&mut self, target: Target) {
        self.pending_focus = Some(target);
        self.settle_focus();
    }

    // Land the pending focus when its content is here; otherwise keep waiting.
    pub(super) fn settle_focus(&mut self) {
        let Some(target) = self.pending_focus else {
            return;
        };
        let done = match target {
            Target::Block { id, newer } => self.settle_block(id, newer),
            Target::Round(turn) => match self
                .structure
                .round(turn)
                .and_then(|round| round.ranges.first())
            {
                Some([id, _]) => self.settle_block(*id, true),
                None => true,
            },
            Target::Position { num, newer } => self.settle_position(num, newer),
            Target::Running => self.walk(self.seq.run_floor()..self.seq.len()),
        };
        if done {
            self.pending_focus = None;
            self.ensure_around();
        }
    }

    fn settle_block(&mut self, id: i64, newer: bool) -> bool {
        if self.seq.num_of(id).is_none() {
            return false;
        }
        let Some(turn) = self.turn_of(id) else {
            return false;
        };
        let ids = self.structure.blocks(turn);
        let Some(at) = ids.iter().position(|held| *held == id) else {
            return true;
        };
        let order: Vec<i64> = if newer {
            ids[at..].to_vec()
        } else {
            ids[..=at].iter().rev().copied().collect()
        };
        let positions: Vec<i64> = order
            .into_iter()
            .filter_map(|id| self.seq.num_of(id))
            .collect();
        self.walk(positions)
    }

    fn settle_position(&mut self, num: i64, newer: bool) -> bool {
        let floor = self.seq.run_floor();
        let Some(slot) = self.seq.at(num) else {
            return true;
        };
        if let Some(id) = slot.id() {
            return self.settle_block(id, newer);
        }
        if matches!(slot, SlotKind::Block { id: None, .. }) && num >= floor {
            let order: Vec<i64> = if newer {
                (num..self.seq.len()).collect()
            } else {
                (floor..=num).rev().collect()
            };
            return self.walk(order);
        }
        if matches!(slot, SlotKind::Notice { .. }) {
            return match self.step(num) {
                Step::Land => true,
                Step::Wait => false,
                Step::Skip => self
                    .block_near(num, !newer)
                    .is_none_or(|id| self.settle_block(id, newer)),
            };
        }
        self.block_near(num, false)
            .is_none_or(|id| self.settle_block(id, true))
    }

    // Try each candidate in order; the first that lands ends the walk, and any that waits does too.
    fn walk(&mut self, order: impl IntoIterator<Item = i64>) -> bool {
        for num in order {
            match self.step(num) {
                Step::Land => return true,
                Step::Wait => return false,
                Step::Skip => {}
            }
        }
        true
    }

    fn step(&mut self, num: i64) -> Step {
        let line = self.sight_line();
        let (aim, missing) = self.with_draw(|draw| {
            let aim = draw.aim(num, line);
            (aim, std::mem::take(&mut draw.missing))
        });
        match aim {
            Probe::Empty => Step::Skip,
            Probe::Missing => {
                if self.ask_turns_of(&missing) {
                    Step::Wait
                } else {
                    Step::Skip
                }
            }
            Probe::Hit((id, row)) => {
                if self.ask_turns_of(&missing) {
                    return Step::Wait;
                }
                self.start = Start::At(id, row);
                Step::Land
            }
        }
    }

    // The row the sight line sits on, inside the granted height.
    fn sight_line(&self) -> usize {
        self.focus_line
            .min(usize::from(self.height.saturating_sub(1)))
    }

    // Ask for the rounds that hold these missing blocks; `false` when none is reachable.
    pub(super) fn ask_turns_of(&mut self, blocks: &[i64]) -> bool {
        let mut turns: Vec<i64> = Vec::new();
        for block in blocks {
            if let Some(turn) = self.turn_of(*block)
                && !turns.contains(&turn)
            {
                turns.push(turn);
            }
        }
        for turn in &turns {
            self.ask_turn(*turn);
        }
        !turns.is_empty()
    }

    // The running round's first position that draws, if any.
    pub(super) fn running_head(&mut self) -> Option<i64> {
        let (floor, len) = (self.seq.run_floor(), self.seq.len());
        (floor..len).find(|num| self.with_draw(|draw| !matches!(draw.head(*num), Probe::Empty)))
    }

    // The nearest block at or past this fixed position, in one direction.
    pub(super) fn block_near(&self, num: i64, older: bool) -> Option<i64> {
        let mut cursor = Some(num);
        while let Some(at) = cursor {
            if let Some(id) = self.seq.at(at).and_then(SlotKind::id) {
                return Some(id);
            }
            cursor = self.seq.step(at, older);
        }
        None
    }

    // The position under the sight line; the newest when following.
    pub(super) fn anchor_slot(&mut self) -> Option<i64> {
        match self.start {
            Start::Latest | Start::Pin(_) => self.seq.newest(),
            Start::At(..) => {
                let line = self.sight_line();
                self.with_draw(|draw| draw.sight(line))
            }
        }
    }

    // The finished block at the sight line; the newest block when the sight is on the newest.
    pub(super) fn anchor_block(&mut self) -> Option<i64> {
        let num = self.anchor_slot()?;
        self.block_near(num, true)
            .or_else(|| self.block_near(num, false))
    }
}
