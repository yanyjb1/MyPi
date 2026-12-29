// Blocks on demand: one round at a time, and the anchor's neighbours.

use super::super::zone::HistoryZone;

impl HistoryZone {
    // The blocks past the prefetch layer's reach in one direction that hold no content.
    fn gaps(&self, older: bool, count: usize) -> Vec<i64> {
        let Some((far, near)) = self.run.reach() else {
            return Vec::new();
        };
        let step = if older { -1 } else { 1 };
        let mut num = if older { far } else { near };
        let mut out = Vec::new();
        let mut seen = 0usize;
        while seen < count {
            num += step;
            let Some(slot) = self.seq.at(num) else {
                break;
            };
            if let Some(id) = slot.id() {
                seen += 1;
                if self.seq.block(num).is_none() {
                    out.push(id);
                }
            }
        }
        out
    }

    // Stock the direction the reader just moved: the blocks past the screen's edge that hold no content go out as one ask, together with what the move itself landed on. A direction that is already stocked asks nothing.
    pub(crate) fn look_ahead(&mut self, older: bool, landed: Vec<i64>) {
        let mut gaps = self.gaps(older, self.overscan);
        for block in &landed {
            if !gaps.contains(block) {
                gaps.push(*block);
            }
        }
        let mut ranges: Vec<[i64; 2]> = Vec::new();
        for block in &gaps {
            let wanted = self
                .turn_of(*block)
                .and_then(|turn| self.structure.round(turn))
                .map_or_else(|| vec![[*block, *block]], |round| round.ranges.clone());
            for range in wanted {
                if !ranges.contains(&range) {
                    ranges.push(range);
                }
            }
        }
        self.request_ranges(ranges);
    }

    // Ask for one round's blocks, unless they are here or already asked for.
    pub(crate) fn ask_turn(&mut self, turn: i64) {
        if let Some(round) = self.structure.round(turn) {
            self.request_ranges(round.ranges.clone());
        }
    }

    // Send one deduplicated `blocks` request for any ranges not yet present or in flight.
    fn request_ranges(&mut self, mut ranges: Vec<[i64; 2]>) {
        ranges.retain(|range| !self.asking.contains(range) && !self.seq.has_range(*range));
        if !ranges.is_empty() {
            self.asking.extend(ranges.iter().copied());
            self.ask("blocks", serde_json::json!({"ranges": ranges}));
        }
    }

    // The round a block belongs to.
    pub(crate) fn turn_of(&self, block: i64) -> Option<i64> {
        self.structure
            .turns()
            .find(|round| round.owns(block))
            .map(|round| round.id)
    }

    // All round ids and the index of the round owning `block`.
    pub(crate) fn round_index_of(&self, block: i64) -> Option<(Vec<i64>, usize)> {
        let turn = self.turn_of(block)?;
        let rounds: Vec<i64> = self.structure.turns().map(|round| round.id).collect();
        let at = rounds.iter().position(|id| *id == turn)?;
        Some((rounds, at))
    }

    // Keep the anchor's own round and its neighbours in hand.
    pub(crate) fn ensure_around(&mut self) {
        let Some((rounds, at)) = self
            .anchor_block()
            .and_then(|block| self.round_index_of(block))
        else {
            return;
        };
        let mut ranges = Vec::new();
        for index in [at.wrapping_sub(1), at, at + 1] {
            if let Some(round) = rounds.get(index).and_then(|id| self.structure.round(*id)) {
                for range in &round.ranges {
                    if !ranges.contains(range) {
                        ranges.push(*range);
                    }
                }
            }
        }
        self.request_ranges(ranges);
    }
}
