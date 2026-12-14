// The local section: the one numbered sequence, its products, and the in-place numbering.

use std::collections::BTreeMap;

use super::content::{Block, Kind as BlockKind};
use super::sequence::Seq;
use super::slot::{Level, Life, Slot, SlotKind};
use crate::ui::tui::zone::main::history::product::compact;
use crate::ui::tui::zone::main::history::product::{self, Opts, Phase, Product, Shape};

// The whole transcript, in render order, with the content and product behind each slot.
#[derive(Default)]
pub struct Local {
    seq: Seq,

    // The oldest and newest positions the prefetch layer still holds rows for.
    reach: Option<(i64, i64)>,

    // A compaction is in flight: its summary lays as rows, not segments.
    compacting: bool,

    // The blocks a finished compaction round holds, and what its banners read.
    marks: BTreeMap<i64, compact::Mark>,
}

impl Local {
    pub fn clear(&mut self) {
        self.seq.clear();
        self.reach = None;
        self.compacting = false;
        self.marks.clear();
    }

    // A compaction started: the running summary stops being an ordinary reply.
    pub fn set_compacting(&mut self, on: bool) {
        self.compacting = on;
    }

    // Whether the running round is the compaction.
    pub fn compacting(&self) -> bool {
        self.compacting
    }

    // The blocks of one compacted round take their banner, unless they already have one.
    pub fn mark_compact(&mut self, blocks: &[i64], mark: compact::Mark) {
        for block in blocks {
            self.marks.entry(*block).or_insert(mark);
        }
    }

    // The figure a compaction left behind, on the blocks of that round that have none yet.
    pub fn set_after(&mut self, blocks: &[i64], after: Option<u64>) {
        for block in blocks {
            if let Some(mark) = self.marks.get_mut(block)
                && mark.after.is_none()
            {
                mark.after = after;
            }
        }
    }

    // What this block's round reads, when it is a compaction at all.
    pub fn mark_of(&self, block: i64) -> Option<compact::Mark> {
        self.marks.get(&block).copied()
    }

    // One block of the restored history: its content comes later.
    pub fn append_older(&mut self, id: i64) -> i64 {
        self.seq.append(SlotKind::Block {
            id: Some(id),
            held: None,
        })
    }

    // A line only this front end has to say: it enters the sequence like everything else.
    pub fn notice(&mut self, text: String, level: Level, life: Life) -> i64 {
        self.seq.notice(text, level, life)
    }

    pub fn kill_short(&mut self) -> Vec<i64> {
        self.seq.kill_short()
    }

    // Whether a lasting line with this text already holds a position.
    pub fn has_notice(&self, text: &str) -> bool {
        self.seq
            .iter()
            .any(|slot| matches!(&slot.kind, SlotKind::Notice { text: held, .. } if held == text))
    }

    // A rewind: the position keeps its number and draws nothing.
    pub fn dead(&mut self, num: i64) {
        self.seq.dead(num);
    }

    pub fn slot(&self, num: i64) -> Option<&Slot> {
        self.seq.at(num)
    }

    // The number after this one, if it holds anything.
    pub fn newer(&self, num: i64) -> Option<i64> {
        let next = num + 1;
        (next < self.seq.len()).then_some(next)
    }

    // The number before this one, if it holds anything.
    pub fn older(&self, num: i64) -> Option<i64> {
        let prev = num - 1;
        (prev >= 0).then_some(prev)
    }

    // The prefetch layer's reach moved: it is what tells the walk where the screen stops.
    pub fn set_reach(&mut self, reach: Option<(i64, i64)>) {
        self.reach = reach;
    }

    // The blocks past the prefetch layer's reach in one direction that hold no content: the slot itself says it, so nothing here needs an index.
    pub fn dry(&self, older: bool, count: usize) -> Vec<i64> {
        let Some((far, near)) = self.reach else {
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
            if let SlotKind::Block { id: Some(id), held } = &slot.kind {
                seen += 1;
                if held.is_none() {
                    out.push(*id);
                }
            }
        }
        out
    }

    // Where a result's card is drawn: its request's position, when both halves are in the sequence.
    pub fn card_at(&self, num: i64) -> Option<i64> {
        let block = self.seq.block(num)?;
        if block.kind != BlockKind::ToolResult {
            return None;
        }
        let call = block.call_id.as_deref()?;
        let request = self.seq.request_num(call)?;
        (request != num).then_some(request)
    }

    // The slot numbers of the exchange this block belongs to, its own included.
    pub fn exchange(&self, block: i64) -> [Option<i64>; 2] {
        let call = self
            .num_of(block)
            .and_then(|num| self.seq.block(num))
            .and_then(|held| held.call_id.as_deref());
        match call.and_then(|call| self.seq.pair(call)) {
            Some(pair) => [pair.request, pair.result],
            None => [self.num_of(block), None],
        }
    }

    // A block's content: it takes the slot its id already has.
    pub fn put(&mut self, block: Block) {
        let id = block.id;
        let num = self.num_of(id);
        self.seq.bind(id, block);
        if let Some(num) = num {
            self.seq.note_pair_at(num);
        }
    }

    // The receipt's own numbering: a position per id, in range order, content still to come.
    pub fn reserve(&mut self, ranges: &[[i64; 2]]) {
        for [lo, hi] in ranges {
            for id in *lo..=*hi {
                if self.num_of(id).is_none() {
                    self.seq.append(SlotKind::Block {
                        id: Some(id),
                        held: None,
                    });
                }
            }
        }
    }

    // Whether this block's content is in hand.
    pub fn has(&self, id: i64) -> bool {
        self.num_of(id)
            .is_some_and(|num| self.seq.block(num).is_some())
    }

    // Whether this position holds a block, content or not.
    pub fn holds_block(&self, num: i64) -> bool {
        matches!(
            self.seq.at(num).map(|slot| &slot.kind),
            Some(SlotKind::Block { .. })
        )
    }

    // Whether the held copy of this block differs from the new one.
    pub fn differs(&self, block: &Block) -> bool {
        self.num_of(block.id)
            .and_then(|num| self.seq.block(num))
            .is_some_and(|old| old != block)
    }

    // Numbers of the slots whose block the conversation no longer owns.
    pub fn unowned(&self, owns: impl Fn(i64) -> bool) -> Vec<i64> {
        self.seq
            .iter()
            .filter_map(|slot| match &slot.kind {
                SlotKind::Block { id: Some(id), .. } if !owns(*id) => Some(slot.num),
                _ => None,
            })
            .collect()
    }

    // The position this block id sits on, if it has one.
    pub fn num_of(&self, block: i64) -> Option<i64> {
        self.seq.num_of(block)
    }

    // The newest finished position.
    pub fn newest(&self) -> Option<i64> {
        self.seq.newest()
    }

    // Whether this session's own blocks have been numbered already.
    pub fn has_now(&self) -> bool {
        self.seq.has_now()
    }

    pub fn len(&self) -> i64 {
        self.seq.len()
    }

    // The first running position: the running round is the contiguous tail of id-less blocks.
    pub fn run_floor(&self) -> i64 {
        self.seq
            .iter()
            .position(|slot| {
                matches!(
                    &slot.kind,
                    SlotKind::Block {
                        id: None,
                        held: Some(_)
                    }
                )
            })
            .map(|at| at as i64)
            .unwrap_or_else(|| self.seq.len())
    }

    // Build the product this position hands over, once per change.
    pub fn prepare(&mut self, num: i64, opts: &Opts<'_>, width: usize) {
        if self.seq.product(num).is_some() {
            return;
        }
        if let Some(product) = self.product_of(num, opts, width)
            && !product.is_empty()
        {
            self.seq.set_product(num, product);
        }
    }

    // What this position draws, as the run takes it.
    pub fn shape(&self, num: i64, width: usize) -> Shape<'_> {
        let Some(slot) = self.seq.at(num) else {
            return Shape::Dead;
        };
        match &slot.kind {
            SlotKind::Next => Shape::Dead,
            SlotKind::Notice { text, level, .. } => {
                Shape::Rows(product::notice_rows(text, *level, width))
            }
            SlotKind::Block { id, held } => match held {
                None => Shape::Missing(id.unwrap_or(0)),
                Some(held) => match &held.product {
                    Some(Product::Text(text)) => {
                        Shape::Segs(text.segs(), held.block.kind == BlockKind::Reasoning)
                    }
                    Some(Product::Fixed(rows)) => Shape::Fixed(rows),
                    None => Shape::Dead,
                },
            },
        }
    }

    // How many segments this position takes; `1` while its content is missing.
    pub fn count(&mut self, num: i64, opts: &Opts<'_>, width: usize) -> usize {
        self.prepare(num, opts, width);
        match self.shape(num, width) {
            Shape::Segs(segs, _) => segs.len(),
            Shape::Fixed(rows) => usize::from(!rows.is_empty()),
            Shape::Rows(rows) => usize::from(!rows.is_empty()),
            Shape::Missing(_) => 1,
            Shape::Dead => 0,
        }
    }

    // The product this position handed over goes; the content stays.
    pub fn drop_product(&mut self, num: i64) {
        self.seq.drop_product(num);
    }

    // Every built product goes: the options or the width moved.
    pub fn drop_products(&mut self) {
        self.seq.drop_products();
    }

    // The text positions whose product grew in place: the run lays their tails again.
    pub fn take_grown(&mut self) -> Vec<(i64, usize)> {
        self.seq.take_grown()
    }

    pub fn text(&mut self, piece: &str) -> i64 {
        self.seq.text(piece)
    }

    pub fn thinking(&mut self, piece: &str) -> i64 {
        self.seq.thinking(piece)
    }

    pub fn boundary(&mut self) {
        self.seq.boundary();
    }

    pub fn wake(&mut self, text: &str) -> i64 {
        self.seq.wake(text)
    }

    pub fn echo(&mut self, text: &str, prefix: Option<&str>, suffix: Option<&str>) -> i64 {
        self.seq.echo(text, prefix, suffix)
    }

    pub fn retract(&mut self) -> Option<i64> {
        self.seq.retract()
    }

    pub fn arguments(&mut self, call: &str, name: &str, piece: &str) -> i64 {
        self.seq.arguments(call, name, piece)
    }

    pub fn tool_start(&mut self, call: &str, name: &str, args: &str, intent: Option<&str>) -> i64 {
        self.seq.tool_start(call, name, args, intent)
    }

    pub fn tool_progress(&mut self, call: &str, piece: &str) -> i64 {
        self.seq.tool_progress(call, piece)
    }

    pub fn tool_end(
        &mut self,
        call: &str,
        items: Vec<super::content::ItemOk>,
        result: &str,
        memo: Option<&str>,
        duration_ms: i64,
        truncated: Option<super::content::Truncation>,
    ) -> i64 {
        self.seq
            .tool_end(call, items, result, memo, duration_ms, truncated)
    }

    // The request position of this call, when it is already in the sequence.
    pub fn request_num(&self, call: &str) -> Option<i64> {
        self.seq.request_num(call)
    }

    // Drop content past the region's budget; the returned numbers lost theirs.
    pub fn evict(&mut self, budget: usize, keep: impl Fn(i64, i64) -> bool) -> Vec<i64> {
        self.seq.evict(budget, keep)
    }
    // The content on this slot, when it is in hand.
    pub fn block(&self, num: i64) -> Option<&Block> {
        self.seq.block(num)
    }

    // Whether any running block carries a failed result: its reason lives in the stored row alone.
    pub fn has_running_failure(&self) -> bool {
        self.seq.iter().any(|slot| {
            matches!(
                &slot.kind,
                SlotKind::Block { id: None, held: Some(held), .. }
                    if held.block.kind == BlockKind::ToolResult
                        && held
                            .block
                            .ok
                            .as_ref()
                            .is_some_and(|items| items.iter().any(|item| !item.ok))
            )
        })
    }

    // The receipt's ids line up with the running blocks: give each running block its id in place. `false` = it does not line up.
    pub fn adopt(&mut self, ranges: &[[i64; 2]]) -> bool {
        let ids: Vec<i64> = ranges
            .iter()
            .flat_map(|[lo, hi]| *lo..=*hi)
            .filter(|id| self.seq.num_of(*id).is_none())
            .collect();
        let run: Vec<i64> = self
            .seq
            .iter()
            .filter_map(|slot| match &slot.kind {
                SlotKind::Block {
                    id: None,
                    held: Some(_),
                } => Some(slot.num),
                _ => None,
            })
            .collect();
        if ids.len() != run.len() {
            return false;
        }
        for (num, id) in run.into_iter().zip(ids) {
            self.seq.assign_id(num, id);
        }
        true
    }

    // The running round lines up with nothing: turn each running block into a tombstone, keeping the numbers and any notice in place.
    pub fn discard_running(&mut self) {
        let run: Vec<i64> = self
            .seq
            .iter()
            .filter_map(|slot| match &slot.kind {
                SlotKind::Block { id: None, .. } => Some(slot.num),
                _ => None,
            })
            .collect();
        for num in run {
            self.dead(num);
        }
        self.seq.boundary();
    }
    fn product_of(&self, num: i64, opts: &Opts<'_>, width: usize) -> Option<Product> {
        let block = self.seq.block(num)?;
        let paired = block
            .call_id
            .as_deref()
            .filter(|_| block.kind == BlockKind::ToolRequest)
            .and_then(|call| self.seq.pair(call))
            .and_then(|pair| pair.result)
            .and_then(|other| self.seq.block(other));
        let running = matches!(
            self.seq.at(num).map(|slot| &slot.kind),
            Some(SlotKind::Block { id: None, .. })
        );
        let phase = match self.mark_of(block.id) {
            Some(mark) => Phase::Done(mark),
            None if self.compacting && running && block.kind == BlockKind::Assistant => {
                Phase::Running
            }
            None => Phase::Off,
        };
        Some(product::of(block, paired, opts, width, phase))
    }
}
