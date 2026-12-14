// Where the reader stands: one slot, one round, or the first block of a round.

use super::focus::{Focus, Target};
use super::local::slot::SlotKind;
use super::prefetch::Start;
use super::zone::HistoryZone;

impl HistoryZone {
    // One whole slot older or newer: its head under the sight line.
    pub(super) fn step_slot(&mut self, older: bool) {
        let Some(from) = self.anchor_slot() else {
            return;
        };
        let mut cursor = self.seq.step(from, older);
        while let Some(num) = cursor {
            if matches!(self.seq.at(num), Some(SlotKind::Block { .. })) {
                self.aim_at(Target::Position { num, newer: !older });
                return;
            }
            cursor = self.seq.step(num, older);
        }
        if !older {
            self.start = Start::Latest;
        }
    }

    // Point at the newest finished round's head.
    fn focus_newest_round(&mut self) {
        let turn = self.structure.turns().next().map(|round| round.id);
        if let Some(turn) = turn {
            self.focus(Focus::Round(turn));
        }
    }

    // One whole round older or newer: its head under the sight line.
    pub(super) fn turn_step(&mut self, older: bool) {
        if matches!(self.start, Start::Latest) {
            if !older {
                self.start = Start::Latest;
                return;
            }
            if self.running_head().is_some() {
                self.focus(Focus::Running);
            } else {
                self.focus_newest_round();
            }
            return;
        }
        let Some(num) = self.anchor_slot() else {
            return;
        };
        let kind = self.seq.at(num);
        // A slot with no id is still the running round: its head is where the reader already stands.
        let running = kind.is_some_and(SlotKind::running);
        let direct = matches!(kind, Some(SlotKind::Block { .. }));
        if running {
            if !older {
                self.start = Start::Latest;
                return;
            }
            if self.running_head().is_some_and(|head| head != num) {
                self.focus(Focus::Running);
            } else {
                self.focus_newest_round();
            }
            return;
        }
        let Some(block) = self.block_near(num, older) else {
            return;
        };
        let Some((rounds, at)) = self.round_index_of(block) else {
            return;
        };
        let next = if direct {
            if older {
                rounds.get(at + 1).copied()
            } else {
                at.checked_sub(1)
                    .and_then(|index| rounds.get(index))
                    .copied()
            }
        } else {
            Some(rounds[at])
        };
        match next {
            Some(turn) => self.focus(Focus::Round(turn)),
            None if !older => self.start = Start::Latest,
            None => {}
        }
    }

    // Put the sight line on the first or last block of the anchor's round.
    pub(super) fn align(&mut self, last: bool) {
        let Some(turn) = self
            .anchor_slot()
            .and_then(|num| self.block_near(num, true))
            .and_then(|block| self.turn_of(block))
        else {
            return;
        };
        if !last {
            self.focus(Focus::Round(turn));
        } else if let Some(id) = self.structure.blocks(turn).into_iter().max() {
            self.aim_at(Target::Block { id, newer: false });
        }
    }

    // The oldest round's head.
    pub(super) fn first(&mut self) {
        if let Some(turn) = self.structure.turns().last().map(|round| round.id) {
            self.focus(Focus::Round(turn));
        }
    }

    // One scroll by rows: the screen moves, and the direction it moved stays stocked.
    pub(super) fn scroll(&mut self, older: bool, rows: usize) {
        let height = usize::from(self.height).max(1);
        let missing = self.with_draw(|draw| {
            draw.scroll(height, older, rows);
            std::mem::take(&mut draw.missing)
        });
        self.look_ahead(older, missing);
    }
}
