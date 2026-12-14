// The one numbered sequence: its slots, the index over the blocks upstream numbered, and the budget.

use std::collections::{BTreeMap, HashMap};

use super::content::{Block, Kind as BlockKind};
use super::slot::{Held, Level, Life, SlotKind};
use crate::ui::tui::zone::main::history::product::{Product, compact};

// Every slot in render order, the content behind it, and the marks a compaction left.
#[derive(Default)]
pub struct Seq {
    slots: Vec<SlotKind>,
    index: HashMap<i64, i64>, // block id -> slot number, for the blocks upstream has numbered
    clock: u64,               // admission stamps: the oldest content leaves the budget first
    held: usize,              // slots that hold content right now; the budget counts these
    open: Option<i64>,        // the slot whose text or thought is still being appended
    pub compacting: bool,
    marks: BTreeMap<i64, compact::Mark>,
}

impl Seq {
    pub fn len(&self) -> i64 {
        self.slots.len() as i64
    }

    pub fn at(&self, num: i64) -> Option<&SlotKind> {
        usize::try_from(num).ok().and_then(|at| self.slots.get(at))
    }

    pub fn at_mut(&mut self, num: i64) -> Option<&mut SlotKind> {
        usize::try_from(num)
            .ok()
            .and_then(|at| self.slots.get_mut(at))
    }

    fn iter(&self) -> impl DoubleEndedIterator<Item = (i64, &SlotKind)> {
        self.slots
            .iter()
            .enumerate()
            .map(|(num, kind)| (num as i64, kind))
    }

    pub fn newest(&self) -> Option<i64> {
        (!self.slots.is_empty()).then(|| self.len() - 1)
    }

    pub fn step(&self, num: i64, older: bool) -> Option<i64> {
        let next = if older { num - 1 } else { num + 1 };
        (0..self.len()).contains(&next).then_some(next)
    }

    pub fn num_of(&self, block: i64) -> Option<i64> {
        self.index.get(&block).copied()
    }

    pub fn clear(&mut self) {
        *self = Seq::default();
    }

    // A position reserved for a block upstream has numbered, its content still to come.
    pub fn hold(&mut self, id: i64) -> i64 {
        let num = self.len();
        self.index.insert(id, num);
        self.slots.push(SlotKind::Block {
            id: Some(id),
            held: None,
        });
        num
    }

    // The receipt's numbers take the places of the running blocks: the index follows.
    pub fn renumber(&mut self, num: i64, id: i64) {
        let Some(SlotKind::Block { id: slot_id, held }) = self.at_mut(num) else {
            return;
        };
        *slot_id = Some(id);
        if held.is_some() {
            self.held += 1;
        }
        self.index.insert(id, num);
    }

    // One more running block at the newest end; it carries no id and no budget.
    pub fn append_running(&mut self, block: Block) -> i64 {
        self.open = None;
        self.clock += 1;
        let num = self.len();
        self.slots.push(SlotKind::Block {
            id: None,
            held: Some(Box::new(Held {
                block,
                product: None,
                at: self.clock,
            })),
        });
        num
    }

    // A rewind or a retracted echo: the slot keeps its number and stops holding a block.
    pub fn dead(&mut self, num: i64) {
        let Some(kind) = self.at_mut(num) else {
            return;
        };
        if let SlotKind::Block { id: Some(id), held } = std::mem::replace(kind, SlotKind::Next) {
            self.index.remove(&id);
            self.held = self.held.saturating_sub(usize::from(held.is_some()));
        }
    }

    pub fn block(&self, num: i64) -> Option<&Block> {
        Some(&self.at(num)?.held()?.block)
    }

    pub fn block_mut(&mut self, num: i64) -> Option<&mut Block> {
        Some(&mut self.at_mut(num)?.held_mut()?.block)
    }

    pub fn product(&self, num: i64) -> Option<&Product> {
        self.at(num)?.held()?.product.as_ref()
    }

    pub fn set_product(&mut self, num: i64, product: Option<Product>) {
        if let Some(held) = self.at_mut(num).and_then(SlotKind::held_mut) {
            held.product = product;
        }
    }

    pub fn drop_products(&mut self) {
        for kind in &mut self.slots {
            if let Some(held) = kind.held_mut() {
                held.product = None;
            }
        }
    }

    // The block content arrives: the position reserved for it takes it.
    pub fn put(&mut self, block: Block) {
        let Some(num) = self.num_of(block.id) else {
            return;
        };
        self.clock += 1;
        let at = self.clock;
        if let Some(SlotKind::Block { held, .. }) = self.at_mut(num) {
            let fresh = held.is_none();
            *held = Some(Box::new(Held {
                block,
                product: None,
                at,
            }));
            self.held += usize::from(fresh);
        }
    }

    pub fn has(&self, id: i64) -> bool {
        self.num_of(id).is_some_and(|num| self.block(num).is_some())
    }

    pub fn has_range(&self, [lo, hi]: [i64; 2]) -> bool {
        (lo..=hi).all(|id| self.has(id))
    }

    // Whether this section already holds a block upstream numbered: a receipt laid it, not a snapshot.
    pub fn has_now(&self) -> bool {
        self.slots.iter().any(|kind| kind.id().is_some())
    }

    pub fn differs(&self, block: &Block) -> bool {
        self.num_of(block.id)
            .and_then(|num| self.block(num))
            .is_some_and(|old| old != block)
    }

    // Whether this position is still streaming.
    pub fn running(&self, num: i64) -> bool {
        self.at(num).is_some_and(SlotKind::running)
    }

    // The first running position: the running round is the contiguous tail of id-less blocks.
    pub fn run_floor(&self) -> i64 {
        self.iter()
            .position(|(_, kind)| kind.running())
            .map_or_else(|| self.len(), |at| at as i64)
    }

    // Whether any running block carries a failed result: its reason lives in the stored row alone.
    pub fn has_running_failure(&self) -> bool {
        self.iter()
            .any(|(_, kind)| kind.running() && kind.held().is_some_and(failed_result))
    }

    // The positions whose block the conversation no longer owns.
    pub fn unowned(&self, owns: impl Fn(i64) -> bool) -> Vec<i64> {
        self.iter()
            .filter_map(|(num, kind)| match kind {
                SlotKind::Block { id: Some(id), .. } if !owns(*id) => Some(num),
                _ => None,
            })
            .collect()
    }

    // The block this text or thought keeps appending to, once a seam left one open.
    pub fn open_slot(&self, kind: BlockKind) -> Option<i64> {
        self.open
            .filter(|num| self.block(*num).is_some_and(|block| block.kind == kind))
    }

    pub fn set_open(&mut self, num: Option<i64>) {
        self.open = num;
    }

    // A line this front end has to say; it takes the newest end and closes the open block.
    pub fn notice(&mut self, text: String, level: Level, life: Life) -> i64 {
        self.open = None;
        let num = self.len();
        self.slots.push(SlotKind::Notice { text, level, life });
        num
    }

    pub fn has_notice(&self, text: &str) -> bool {
        self.iter()
            .any(|(_, kind)| matches!(kind, SlotKind::Notice { text: held, .. } if held == text))
    }

    // Every short line expires: its slot keeps its number and draws nothing.
    pub fn kill_short(&mut self) -> Vec<i64> {
        let mut gone = Vec::new();
        for (num, kind) in self.slots.iter_mut().enumerate() {
            if matches!(
                kind,
                SlotKind::Notice {
                    life: Life::Short,
                    ..
                }
            ) {
                *kind = SlotKind::Next;
                gone.push(num as i64);
            }
        }
        gone
    }

    // The echo opened nothing: the user block this front end put out goes to a tombstone.
    pub fn retract(&mut self) -> Option<i64> {
        let num = self.iter().rev().find_map(|(num, kind)| {
            matches!(kind, SlotKind::Block { id: None, held: Some(held), .. } if held.block.kind == BlockKind::User)
                .then_some(num)
        })?;
        self.dead(num);
        Some(num)
    }

    // The request and the result position of the exchange this call id names.
    pub fn halves(&self, call: &str) -> [Option<i64>; 2] {
        let mut out = [None, None];
        for (num, kind) in self.iter() {
            let Some(held) = kind.held() else {
                continue;
            };
            if held.block.call_id.as_deref() == Some(call) {
                let side = usize::from(held.block.kind == BlockKind::ToolResult);
                out[side].get_or_insert(num);
            }
        }
        out
    }

    // The exchange this position belongs to, when its block names a call.
    pub fn exchange(&self, num: i64) -> [Option<i64>; 2] {
        match self.block(num).and_then(|block| block.call_id.as_deref()) {
            Some(call) => self.halves(call),
            None => [None, None],
        }
    }

    // Where a result's card is drawn: its request's position, when both halves are in the sequence.
    pub fn card_at(&self, num: i64) -> Option<i64> {
        (self.block(num)?.kind == BlockKind::ToolResult)
            .then(|| self.exchange(num)[0])
            .flatten()
            .filter(|request| *request != num)
    }

    // The banner a compaction round left on this block.
    pub fn mark_of(&self, block: i64) -> Option<compact::Mark> {
        self.marks.get(&block).copied()
    }

    // The marks a compaction round puts on its blocks; a block that has one keeps it.
    pub fn mark_round(&mut self, blocks: &[i64], mark: compact::Mark) {
        for block in blocks {
            self.marks.entry(*block).or_insert(mark);
        }
    }

    // The figure a compaction left behind, on the blocks of that round that have none yet.
    pub fn mark_after(&mut self, blocks: &[i64], after: Option<u64>) {
        for block in blocks {
            if let Some(mark) = self.marks.get_mut(block)
                && mark.after.is_none()
            {
                mark.after = after;
            }
        }
    }

    // Drop content until the region holds `budget` blocks; an exchange is kept or dropped as one, since a card draws both halves.
    pub fn evict(&mut self, budget: usize, keep: impl Fn(i64, i64) -> bool) -> Vec<i64> {
        if self.held <= budget {
            return Vec::new();
        }
        let mut candidates: Vec<(u64, i64, i64)> = self
            .iter()
            .filter_map(|(num, kind)| {
                let held = kind.held()?;
                Some((held.at, num, kind.id()?))
            })
            .collect();
        candidates.sort_unstable();
        let mut out = Vec::new();
        for (_, num, id) in candidates {
            if self.held <= budget {
                break;
            }
            if self.block(num).is_none() || keep(id, num) {
                continue;
            }
            let partner = self
                .exchange(num)
                .into_iter()
                .flatten()
                .find(|other| *other != num && self.block(*other).is_some());
            if let Some(other) = partner
                && keep(self.block(other).map_or(0, |block| block.id), other)
            {
                continue;
            }
            for victim in std::iter::once(num).chain(partner) {
                if let Some(SlotKind::Block { held, .. }) = self.at_mut(victim) {
                    *held = None;
                }
                self.held -= 1;
                out.push(victim);
            }
        }
        out
    }
}

// Whether a held block answered with a failure somewhere in its items.
fn failed_result(held: &Held) -> bool {
    held.block.kind == BlockKind::ToolResult
        && held
            .block
            .ok
            .as_ref()
            .is_some_and(|items| items.iter().any(|item| !item.ok))
}
