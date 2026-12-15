// The structural window: which blocks each round holds.

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub id: i64,
    pub ranges: Vec<[i64; 2]>,
    pub compact: bool,
}

impl Turn {
    pub fn new(id: i64, ranges: Vec<[i64; 2]>, compact: bool) -> Turn {
        Turn {
            id,
            ranges,
            compact,
        }
    }

    pub fn owns(&self, block: i64) -> bool {
        self.ranges
            .iter()
            .any(|[lo, hi]| *lo <= block && block <= *hi)
    }

    // Every block this round names, in range order.
    pub fn blocks(&self) -> impl Iterator<Item = i64> + '_ {
        self.ranges.iter().flat_map(|[lo, hi]| *lo..=*hi)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Structure {
    // Keyed by round id: key order is round order.
    turns: BTreeMap<i64, Turn>,
    // Sorted, merged closed intervals across every round for O(log N) ownership checks.
    ranges: Vec<[i64; 2]>,
}

impl Structure {
    // A named round arrives; an unnamed single block cuts to that block, everything after it going.
    pub fn update(&mut self, turn: Option<i64>, blocks: &[[i64; 2]], compact: bool) {
        let Some(id) = turn else {
            if let [block] = blocks
                && block[0] == block[1]
            {
                self.cut_to(block[0]);
            }
            return;
        };
        let replaced = self
            .turns
            .insert(id, Turn::new(id, blocks.to_vec(), compact))
            .is_some();
        if !replaced && self.append_ranges(blocks) {
            return;
        }
        self.rebuild_ranges();
    }

    // One `call init` answer's `structure`: `[{turn, ranges, compact}, …]`, oldest first.
    pub fn of(snapshot: &Value) -> Structure {
        let mut out = Structure::default();
        for entry in snapshot.as_array().into_iter().flatten() {
            let Some(id) = entry.get("turn").and_then(Value::as_i64) else {
                continue;
            };
            let ranges = entry.get("ranges").and_then(ranges_of).unwrap_or_default();
            let compact = entry
                .get("compact")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            out.update(Some(id), &ranges, compact);
        }
        out
    }

    pub fn owns(&self, block: i64) -> bool {
        let idx = self.ranges.partition_point(|[lo, _]| *lo <= block);
        idx > 0 && block <= self.ranges[idx - 1][1]
    }

    pub fn round(&self, id: i64) -> Option<&Turn> {
        self.turns.get(&id)
    }

    // Every block one round names.
    pub fn blocks(&self, id: i64) -> Vec<i64> {
        self.round(id)
            .map(|turn| turn.blocks().collect())
            .unwrap_or_default()
    }

    // Newest first.
    pub fn turns(&self) -> impl DoubleEndedIterator<Item = &Turn> {
        self.turns.values().rev()
    }
    // Every block a compaction round owns, newest round first.
    pub fn compact_blocks(&self) -> Vec<i64> {
        let mut out = Vec::new();
        for turn in self.turns.values().rev().filter(|turn| turn.compact) {
            out.extend(turn.blocks());
        }
        out
    }

    pub fn clear(&mut self) {
        self.turns.clear();
        self.ranges.clear();
    }

    fn cut_to(&mut self, block: i64) {
        let Some((id, compact, kept)) = self
            .turns
            .iter()
            .find(|(_, turn)| turn.owns(block))
            .map(|(id, turn)| (*id, turn.compact, before_block(&turn.ranges, block)))
        else {
            return;
        };
        self.turns.split_off(&id);
        if !kept.is_empty() {
            self.turns.insert(id, Turn::new(id, kept, compact));
        }
        self.rebuild_ranges();
    }

    // Fast-path append when incoming ranges are already ordered past the current tail.
    fn append_ranges(&mut self, blocks: &[[i64; 2]]) -> bool {
        let mut tail = self.ranges.last().copied();
        for &[lo, hi] in blocks {
            if lo > hi {
                return false;
            }
            if let Some([_, prev_hi]) = tail
                && lo < prev_hi
            {
                return false;
            }
            tail = Some([lo, hi]);
        }
        for &[lo, hi] in blocks {
            if let Some(last) = self.ranges.last_mut()
                && lo <= last[1].saturating_add(1)
            {
                last[1] = last[1].max(hi);
            } else {
                self.ranges.push([lo, hi]);
            }
        }
        true
    }

    fn rebuild_ranges(&mut self) {
        self.ranges.clear();
        for turn in self.turns.values() {
            self.ranges
                .extend(turn.ranges.iter().copied().filter(|[lo, hi]| lo <= hi));
        }
        self.ranges.sort_unstable_by_key(|[lo, hi]| (*lo, *hi));
        let mut merged: Vec<[i64; 2]> = Vec::with_capacity(self.ranges.len());
        for [lo, hi] in self.ranges.drain(..) {
            if let Some(last) = merged.last_mut()
                && lo <= last[1].saturating_add(1)
            {
                last[1] = last[1].max(hi);
            } else {
                merged.push([lo, hi]);
            }
        }
        self.ranges = merged;
    }
}

fn before_block(ranges: &[[i64; 2]], cut: i64) -> Vec<[i64; 2]> {
    let mut out = Vec::new();
    for [lo, hi] in ranges {
        if *lo >= cut {
            break;
        }
        out.push([*lo, (*hi).min(cut - 1)]);
    }
    out
}

// A frame's ranges: `[[lo, hi], …]`.
pub fn ranges_of(value: &Value) -> Option<Vec<[i64; 2]>> {
    let mut out = Vec::new();
    for item in value.as_array()? {
        let pair = item.as_array()?;
        if pair.len() != 2 {
            return None;
        }
        out.push([pair[0].as_i64()?, pair[1].as_i64()?]);
    }
    Some(out)
}
