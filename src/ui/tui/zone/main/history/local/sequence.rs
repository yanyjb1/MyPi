// The one numbered sequence: every block and notice on a slot number, finished or still running.

use std::collections::HashMap;

use super::content::{Block, ItemOk, Kind as BlockKind, Truncation};
use super::slot::{Held, Level, Life, Slot, SlotKind};
use crate::ui::tui::zone::main::history::product::Product;

// The two sides of one tool exchange, by slot number.
#[derive(Default, Clone, Copy)]
pub(crate) struct Pair {
    pub request: Option<i64>,
    pub result: Option<i64>,
}

// Every slot in render order, plus the running turn's open tail and its cache.
#[derive(Default)]
pub struct Seq {
    slots: Vec<Slot>,
    // Block id to slot number, for the blocks upstream has already numbered.
    index: HashMap<i64, i64>,
    pairs: HashMap<String, Pair>,
    clock: u64,
    // Slots that hold finished content right now: the budget counts these.
    held: usize,
    // The slot whose text or thinking is still being appended.
    open: Option<i64>,
    // Slots whose text grew in place, and the piece the run must lay again from.
    grown: HashMap<i64, usize>,
}

impl Seq {
    // The next admission stamp: the eviction order.
    pub fn stamp(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    pub fn len(&self) -> i64 {
        self.slots.len() as i64
    }

    // One more slot at the newest end.
    pub fn append(&mut self, kind: SlotKind) -> i64 {
        let num = self.slots.len() as i64;
        match &kind {
            SlotKind::Block {
                id: Some(id),
                held: Some(_),
            } => {
                self.index.insert(*id, num);
                self.held += 1;
            }
            SlotKind::Block { id: Some(id), .. } => {
                self.index.insert(*id, num);
            }
            _ => {}
        }
        self.slots.push(Slot { num, kind });
        num
    }

    // A short line expires: its slot keeps its number and draws nothing.
    pub fn kill_short(&mut self) -> Vec<i64> {
        let mut gone = Vec::new();
        for slot in &mut self.slots {
            if let SlotKind::Notice {
                life: Life::Short, ..
            } = slot.kind
            {
                slot.kind = SlotKind::Next;
                gone.push(slot.num);
            }
        }
        gone
    }

    // A rewind or a retracted echo: the slot keeps its number and stops holding a block.
    pub fn dead(&mut self, num: i64) {
        let (id, filled) = match self.at(num).map(|slot| &slot.kind) {
            Some(SlotKind::Block { id: Some(id), held }) => (Some(*id), held.is_some()),
            _ => (None, false),
        };
        if let Some(id) = id {
            self.index.remove(&id);
        }
        if filled {
            self.held = self.held.saturating_sub(1);
        }
        if let Some(slot) = self.slots.get_mut(num as usize) {
            slot.kind = SlotKind::Next;
        }
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.index.clear();
        self.pairs.clear();
        self.clock = 0;
        self.held = 0;
        self.open = None;
        self.grown.clear();
    }

    pub fn at(&self, num: i64) -> Option<&Slot> {
        if num < 0 {
            return None;
        }
        self.slots.get(num as usize)
    }

    pub fn at_mut(&mut self, num: i64) -> Option<&mut Slot> {
        if num < 0 {
            return None;
        }
        self.slots.get_mut(num as usize)
    }

    // Oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Slot> {
        self.slots.iter()
    }

    // The newest number handed out, if any.
    pub fn newest(&self) -> Option<i64> {
        self.slots.last().map(|slot| slot.num)
    }

    pub fn num_of(&self, block: i64) -> Option<i64> {
        self.index.get(&block).copied()
    }

    // Whether any block already carries a backend id.
    pub fn has_now(&self) -> bool {
        self.iter()
            .any(|slot| matches!(&slot.kind, SlotKind::Block { id: Some(_), .. }))
    }

    // The content on this slot, when it is in hand.
    pub fn block(&self, num: i64) -> Option<&Block> {
        match &self.at(num)?.kind {
            SlotKind::Block {
                held: Some(held), ..
            } => Some(&held.block),
            _ => None,
        }
    }

    // The product this slot's block handed over, when it was built.
    pub fn product(&self, num: i64) -> Option<&Product> {
        match &self.at(num)?.kind {
            SlotKind::Block {
                held: Some(held), ..
            } => held.product.as_ref(),
            _ => None,
        }
    }

    // Keep the built product on the slot.
    pub fn set_product(&mut self, num: i64, product: Product) {
        if let Some(SlotKind::Block {
            held: Some(held), ..
        }) = self.at_mut(num).map(|slot| &mut slot.kind)
        {
            held.product = Some(product);
        }
    }

    pub fn drop_product(&mut self, num: i64) {
        if let Some(SlotKind::Block {
            held: Some(held), ..
        }) = self.at_mut(num).map(|slot| &mut slot.kind)
        {
            held.product = None;
        }
    }

    pub fn drop_products(&mut self) {
        for slot in &mut self.slots {
            if let SlotKind::Block {
                held: Some(held), ..
            } = &mut slot.kind
            {
                held.product = None;
            }
        }
    }

    // The block content arrives: the reserved slot it belongs to takes it.
    pub fn bind(&mut self, id: i64, block: Block) {
        let Some(num) = self.num_of(id) else {
            return;
        };
        let at = self.stamp();
        let empty = matches!(
            self.at(num).map(|slot| &slot.kind),
            Some(SlotKind::Block { held: None, .. })
        );
        if empty {
            self.held += 1;
        }
        if let Some(SlotKind::Block { held, .. }) = self.at_mut(num).map(|slot| &mut slot.kind) {
            *held = Some(Box::new(Held {
                block,
                product: None,
                at,
            }));
        }
    }

    // Give a running slot the backend id it just earned, keeping its number and content.
    pub fn assign_id(&mut self, num: i64, id: i64) {
        let Seq {
            slots, index, held, ..
        } = self;
        let Some(slot) = slots.get_mut(num as usize) else {
            return;
        };
        let SlotKind::Block {
            id: slot_id,
            held: content,
        } = &mut slot.kind
        else {
            return;
        };
        *slot_id = Some(id);
        if let Some(held_block) = content {
            held_block.block.id = id;
            *held += 1;
        }
        index.insert(id, num);
    }

    // The exchange this call id names, as this region knows it.
    pub fn pair(&self, call: &str) -> Option<Pair> {
        self.pairs.get(call).copied()
    }

    pub fn request_num(&self, call: &str) -> Option<i64> {
        self.pairs.get(call).and_then(|pair| pair.request)
    }

    // The pair index follows the content: a request or a result names its half by number.
    pub fn note_pair_at(&mut self, num: i64) {
        let Some(slot) = self.slots.get(num as usize) else {
            return;
        };
        let SlotKind::Block {
            held: Some(held), ..
        } = &slot.kind
        else {
            return;
        };
        let Some(call) = held.block.call_id.clone() else {
            return;
        };
        let kind = held.block.kind;
        let pair = self.pairs.entry(call).or_default();
        match kind {
            BlockKind::ToolRequest => pair.request = Some(num),
            BlockKind::ToolResult => pair.result = Some(num),
            _ => {}
        }
    }

    // Drop content until the region holds `budget` blocks; an exchange is kept or dropped as one, since a card draws both halves.
    pub fn evict(&mut self, budget: usize, keep: impl Fn(i64, i64) -> bool) -> Vec<i64> {
        if self.held <= budget {
            return Vec::new();
        }
        let mut candidates: Vec<(u64, i64, i64)> = self
            .slots
            .iter()
            .filter_map(|slot| match &slot.kind {
                SlotKind::Block {
                    id: Some(id),
                    held: Some(held),
                } => Some((held.at, slot.num, *id)),
                _ => None,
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
                .partner(num)
                .filter(|other| self.block(*other).is_some());
            if let Some(other) = partner {
                let other_id = self.block(other).map(|block| block.id).unwrap_or(0);
                if keep(other_id, other) {
                    continue;
                }
            }
            for victim in std::iter::once(num).chain(partner) {
                if let Some(SlotKind::Block { held, .. }) =
                    self.at_mut(victim).map(|slot| &mut slot.kind)
                {
                    *held = None;
                }
                self.held -= 1;
                out.push(victim);
            }
        }
        out
    }

    // The other half of this block's exchange, when it has content.
    fn partner(&self, num: i64) -> Option<i64> {
        let call = self.block(num)?.call_id.as_deref()?;
        let pair = self.pairs.get(call)?;
        let other = if pair.request == Some(num) {
            pair.result
        } else {
            pair.request
        }?;
        (other != num).then_some(other)
    }

    // A text piece: append to the open assistant block, or open one.
    pub fn text(&mut self, piece: &str) -> i64 {
        let num = self.grow(BlockKind::Assistant, piece);
        self.regrow(num);
        num
    }

    // A thought piece: append to the open reasoning block, or open one.
    pub fn thinking(&mut self, piece: &str) -> i64 {
        let num = self.grow(BlockKind::Reasoning, piece);
        self.regrow(num);
        num
    }

    // Text positions whose product grew in place: the run lays their tails again.
    pub fn take_grown(&mut self) -> Vec<(i64, usize)> {
        std::mem::take(&mut self.grown).into_iter().collect()
    }

    pub fn boundary(&mut self) {
        self.open = None;
    }

    // One wake message, its own block: the text names the reminder.
    pub fn wake(&mut self, text: &str) -> i64 {
        let mut block = blank(BlockKind::Wake, None);
        block.text = Some(text.to_string());
        self.open = None;
        self.append_running(block)
    }

    // A message this front end just put out: it takes its place by arrival, like everything else.
    pub fn echo(&mut self, text: &str, prefix: Option<&str>, suffix: Option<&str>) -> i64 {
        self.open = None;
        let mut block = blank(BlockKind::User, None);
        block.text = Some(text.to_string());
        block.prefix = prefix.map(str::to_string);
        block.suffix = suffix.map(str::to_string);
        self.append_running(block)
    }

    // The echo opened nothing: the user block this front end put out goes to a tombstone.
    pub fn retract(&mut self) -> Option<i64> {
        let num = self.slots.iter().rev().find_map(|slot| match &slot.kind {
            SlotKind::Block {
                id: None,
                held: Some(held),
            } if held.block.kind == BlockKind::User => Some(slot.num),
            _ => None,
        })?;
        self.dead(num);
        Some(num)
    }

    // A line only this front end says: it closes whatever block was still growing.
    pub fn notice(&mut self, text: String, level: Level, life: Life) -> i64 {
        self.open = None;
        let num = self.slots.len() as i64;
        self.slots.push(Slot {
            num,
            kind: SlotKind::Notice { text, level, life },
        });
        num
    }

    pub fn arguments(&mut self, call: &str, name: &str, piece: &str) -> i64 {
        let num = self.request(call);
        if let Some(SlotKind::Block {
            held: Some(held), ..
        }) = self.at_mut(num).map(|slot| &mut slot.kind)
        {
            if !name.is_empty() && held.block.name.as_deref().is_none_or(str::is_empty) {
                held.block.name = Some(name.to_string());
            }
            held.block
                .args
                .get_or_insert_with(String::new)
                .push_str(piece);
        }
        num
    }

    pub fn tool_start(&mut self, call: &str, name: &str, args: &str, intent: Option<&str>) -> i64 {
        let num = self.request(call);
        if let Some(SlotKind::Block {
            held: Some(held), ..
        }) = self.at_mut(num).map(|slot| &mut slot.kind)
        {
            held.block.name = Some(name.to_string());
            held.block.args = Some(args.to_string());
            held.block.intent = intent.map(str::to_string);
        }
        num
    }

    pub fn tool_progress(&mut self, call: &str, piece: &str) -> i64 {
        let num = self.result(call);
        if let Some(SlotKind::Block {
            held: Some(held), ..
        }) = self.at_mut(num).map(|slot| &mut slot.kind)
        {
            held.block
                .result
                .get_or_insert_with(String::new)
                .push_str(piece);
        }
        num
    }

    pub fn tool_end(
        &mut self,
        call: &str,
        items: Vec<ItemOk>,
        result: &str,
        memo: Option<&str>,
        duration_ms: i64,
        truncated: Option<Truncation>,
    ) -> i64 {
        let num = self.result(call);
        if let Some(SlotKind::Block {
            held: Some(held), ..
        }) = self.at_mut(num).map(|slot| &mut slot.kind)
        {
            held.block.ok = Some(items);
            held.block.result = Some(result.to_string());
            held.block.memo = memo.map(str::to_string);
            held.block.duration_ms = duration_ms;
            held.block.truncated = truncated;
        }
        num
    }

    // One more running block at the newest end; it carries no id and no budget.
    fn append_running(&mut self, block: Block) -> i64 {
        let at = self.stamp();
        let num = self.slots.len() as i64;
        self.slots.push(Slot {
            num,
            kind: SlotKind::Block {
                id: None,
                held: Some(Box::new(Held {
                    block,
                    product: None,
                    at,
                })),
            },
        });
        num
    }

    // The open text product takes the new piece: only its tail is split again.
    fn regrow(&mut self, num: i64) {
        let Seq { slots, grown, .. } = self;
        let Some(slot) = slots.get_mut(num as usize) else {
            return;
        };
        let SlotKind::Block {
            held: Some(held), ..
        } = &mut slot.kind
        else {
            return;
        };
        let Some(body) = held.block.text.as_deref() else {
            return;
        };
        let Some(Product::Text(text)) = held.product.as_mut() else {
            return;
        };
        let from = text.tail_index();
        text.grow(body);
        grown
            .entry(num)
            .and_modify(|at| *at = (*at).min(from))
            .or_insert(from);
    }

    // Append to the open block of this kind, or open one.
    fn grow(&mut self, kind: BlockKind, piece: &str) -> i64 {
        let num = match self
            .open
            .filter(|num| matches!(self.block_kind_at(*num), Some(k) if k == kind))
        {
            Some(num) => num,
            None => {
                let mut block = blank(kind, None);
                block.text = Some(String::new());
                let num = self.append_running(block);
                self.open = Some(num);
                num
            }
        };
        if let Some(SlotKind::Block {
            held: Some(held), ..
        }) = self.at_mut(num).map(|slot| &mut slot.kind)
            && let Some(text) = held.block.text.as_mut()
        {
            text.push_str(piece);
        }
        num
    }

    fn block_kind_at(&self, num: i64) -> Option<BlockKind> {
        match self.at(num).map(|slot| &slot.kind) {
            Some(SlotKind::Block {
                held: Some(held), ..
            }) => Some(held.block.kind),
            _ => None,
        }
    }

    fn request(&mut self, call: &str) -> i64 {
        if let Some(num) = self.pairs.get(call).and_then(|pair| pair.request) {
            return num;
        }
        let mut block = blank(BlockKind::ToolRequest, Some(call));
        block.ok = None;
        let num = self.append_running(block);
        self.pairs.entry(call.to_string()).or_default().request = Some(num);
        num
    }

    fn result(&mut self, call: &str) -> i64 {
        if let Some(num) = self.pairs.get(call).and_then(|pair| pair.result) {
            return num;
        }
        let mut block = blank(BlockKind::ToolResult, Some(call));
        block.result = Some(String::new());
        let num = self.append_running(block);
        self.pairs.entry(call.to_string()).or_default().result = Some(num);
        num
    }
}

fn blank(kind: BlockKind, call_id: Option<&str>) -> Block {
    Block {
        id: 0,
        kind,
        content: None,
        text: None,
        prefix: None,
        suffix: None,
        name: None,
        args: None,
        intent: None,
        call_id: call_id.map(str::to_string),
        ok: None,
        result: None,
        memo: None,
        duration_ms: 0,
        truncated: None,
    }
}
