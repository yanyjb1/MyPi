// Aiming the window at a block: resolve the target, wait for its content, land.

use super::local::slot::SlotKind;
use super::prefetch::{Aim, Head, Start};
use super::zone::HistoryZone;

// What a caller asks the window to point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    // One block of the finished conversation; an undrawable block looks older.
    Block(i64),

    // One round's head; an undrawable head looks newer.
    Round(i64),

    // The running round's head.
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

// What one slot holds, copied out of the section.
enum Which {
    Next,
    Notice,
    Block(i64),
    Running,
}

impl HistoryZone {
    // Point the window at a target: the block's content and the rows above it must be in hand before it moves.
    pub fn focus(&mut self, target: Focus) {
        self.pending_focus = Some(match target {
            Focus::Block(id) => Target::Block { id, newer: false },
            Focus::Round(turn) => Target::Round(turn),
            Focus::Running => Target::Running,
        });
        self.settle_focus();
    }

    // Point the window at one render position; `older` is the direction to keep looking.
    pub(super) fn focus_at(&mut self, num: i64, older: bool) {
        self.pending_focus = Some(Target::Position { num, newer: !older });
        self.settle_focus();
    }

    // The same aim with a block head as the first candidate.
    pub(super) fn focus_block(&mut self, id: i64, newer: bool) {
        self.pending_focus = Some(Target::Block { id, newer });
        self.settle_focus();
    }

    // Land the pending focus when its content is here; otherwise keep waiting.
    pub(super) fn settle_focus(&mut self) {
        let Some(target) = self.pending_focus else {
            return;
        };
        let done = match target {
            Target::Block { id, newer } => self.settle_block(id, newer),
            Target::Round(turn) => self.settle_round(turn),
            Target::Position { num, newer } => self.settle_position(num, newer),
            Target::Running => self.settle_running(),
        };
        if done {
            self.pending_focus = None;
            self.ensure_around();
        }
    }

    fn settle_round(&mut self, turn: i64) -> bool {
        let head = self
            .structure
            .turns()
            .find(|round| round.id == turn)
            .and_then(|round| round.ranges.first())
            .map(|[lo, _]| *lo);
        match head {
            Some(id) => self.settle_block(id, true),
            None => true,
        }
    }

    fn settle_block(&mut self, id: i64, newer: bool) -> bool {
        if self.local.num_of(id).is_none() {
            return false;
        }
        let Some(turn) = self.turn_of(id) else {
            return false;
        };
        let ids = self.round_ids(turn);
        let Some(at) = ids.iter().position(|held| *held == id) else {
            return true;
        };
        let order: Vec<i64> = if newer {
            ids[at..].to_vec()
        } else {
            ids[..=at].iter().rev().copied().collect()
        };
        for id in order {
            if let Some(num) = self.local.num_of(id) {
                match self.step(num) {
                    Step::Land => return true,
                    Step::Wait => return false,
                    Step::Skip => {}
                }
            }
        }
        true
    }

    fn settle_position(&mut self, num: i64, newer: bool) -> bool {
        let floor = self.local.run_floor();
        let which = self.local.slot(num).map(|slot| match &slot.kind {
            SlotKind::Next => Which::Next,
            SlotKind::Notice { .. } => Which::Notice,
            SlotKind::Block { id: Some(id), .. } => Which::Block(*id),
            SlotKind::Block { id: None, .. } => {
                if num >= floor {
                    Which::Running
                } else {
                    Which::Next
                }
            }
        });
        let Some(which) = which else {
            return true;
        };
        match which {
            Which::Running => {
                let order: Vec<i64> = if newer {
                    (num..self.local.len()).collect()
                } else {
                    (floor..=num).rev().collect()
                };
                for pos in order {
                    match self.step(pos) {
                        Step::Land => return true,
                        Step::Wait => return false,
                        Step::Skip => {}
                    }
                }
                true
            }
            Which::Next => match self.block_near(num, false) {
                Some(id) => self.settle_block(id, true),
                None => true,
            },
            Which::Notice => match self.step(num) {
                Step::Land => true,
                Step::Wait => false,
                Step::Skip => match self.block_near(num, !newer) {
                    Some(id) => self.settle_block(id, newer),
                    None => true,
                },
            },
            Which::Block(id) => self.settle_block(id, newer),
        }
    }

    fn settle_running(&mut self) -> bool {
        let floor = self.local.run_floor();
        let len = self.local.len();
        for num in floor..len {
            match self.step(num) {
                Step::Land => return true,
                Step::Wait => return false,
                Step::Skip => {}
            }
        }
        true
    }

    fn step(&mut self, num: i64) -> Step {
        let line = self
            .focus_line
            .min(usize::from(self.height.saturating_sub(1)));
        let aim = self.with_draw(|local, run, range, opts| range.aim(run, local, opts, num, line));
        match aim {
            Aim::Empty => Step::Skip,
            Aim::Missing(blocks) => {
                if self.ask_blocks(&blocks) {
                    Step::Wait
                } else {
                    Step::Skip
                }
            }
            Aim::Top { top, missing } => {
                if self.ask_blocks(&missing) {
                    return Step::Wait;
                }
                self.with_draw(|_, _, range, _| range.anchor(top));
                Step::Land
            }
        }
    }

    // Ask for the rounds that hold these missing blocks; `false` when none is reachable.
    fn ask_blocks(&mut self, blocks: &[i64]) -> bool {
        let mut turns: Vec<i64> = Vec::new();
        for block in blocks {
            let Some(turn) = self.turn_of(*block) else {
                continue;
            };
            if !turns.contains(&turn) {
                turns.push(turn);
            }
        }
        let asked = !turns.is_empty();
        for turn in turns {
            self.ask_turn(turn);
        }
        asked
    }

    fn round_ids(&self, turn: i64) -> Vec<i64> {
        self.structure
            .turns()
            .find(|round| round.id == turn)
            .map(|round| round.ranges.iter().flat_map(|[lo, hi]| *lo..=*hi).collect())
            .unwrap_or_default()
    }

    // The running round's first position that draws, if any.
    pub(super) fn running_head(&mut self) -> Option<i64> {
        let floor = self.local.run_floor();
        let len = self.local.len();
        for num in floor..len {
            if self.draws(num) {
                return Some(num);
            }
        }
        None
    }

    fn draws(&mut self, num: i64) -> bool {
        self.with_draw(|local, run, _, opts| !matches!(run.head(local, opts, num), Head::Empty))
    }

    // The nearest block at or past this fixed position, in one direction.
    pub(super) fn block_near(&self, num: i64, older: bool) -> Option<i64> {
        let mut cursor = Some(num);
        while let Some(at) = cursor {
            if let Some(slot) = self.local.slot(at)
                && let SlotKind::Block { id: Some(id), .. } = &slot.kind
                && *id > 0
            {
                return Some(*id);
            }
            cursor = if older {
                self.local.older(at)
            } else {
                self.local.newer(at)
            };
        }
        None
    }

    // The position under the sight line; the newest when following.
    pub(super) fn anchor_slot(&mut self) -> Option<i64> {
        match self.range.start() {
            Start::Latest | Start::Pin(_) => self.local.newest(),
            Start::At(..) => {
                let line = self
                    .focus_line
                    .min(usize::from(self.height.saturating_sub(1)));
                self.with_draw(|local, run, range, opts| range.sight(run, local, opts, line))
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
