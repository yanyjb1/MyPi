// What one block hands to the layers below: segments, rows, or nothing.

use super::super::local::content::{Block, Kind as BlockKind};
use super::super::local::slot::SlotKind;
use super::super::row::Row;
use super::opts::Opts;
use super::segment::Segment;
use super::text::Text;

// One block's product: segments, or rows laid at a width.
pub enum Product {
    // Segments; the color layer lays each at the width it has.
    Text(Text),
    // Rows laid at a width; a resize drops them.
    Fixed(Vec<Row>),
}

impl Product {
    // Nothing to lay: a result block, or a block of empty text.
    pub(crate) fn is_empty(&self) -> bool {
        match self {
            Product::Text(text) => text.is_empty(),
            Product::Fixed(rows) => rows.is_empty(),
        }
    }
}

// What one position hands to the run.
pub enum Shape<'a> {
    Segs(&'a [Segment], bool),
    Fixed(&'a [Row]),
    // Rows built on the spot: a line this front end says.
    Rows(Vec<Row>),
    // The position's content is not in hand.
    Missing(i64),
    // The position draws nothing.
    Dead,
}

impl Shape<'_> {
    // How many segments this shape hands the run.
    pub fn count(&self) -> usize {
        match self {
            Shape::Segs(segs, _) => segs.len(),
            Shape::Fixed(rows) => usize::from(!rows.is_empty()),
            Shape::Rows(rows) => usize::from(!rows.is_empty()),
            Shape::Missing(_) => 1,
            Shape::Dead => 0,
        }
    }
}

// Whether a position belongs to a compaction round, and which end of it.
pub(crate) enum Phase {
    // An ordinary block.
    Off,
    // The compaction is running: the summary is still arriving.
    Running,
    // The round is over, and the mark says what its banners read.
    Done(super::compact::Mark),
}

// What one slot draws at this width, as the run takes it.
pub fn shape_of(slot: Option<&SlotKind>, width: usize) -> Shape<'_> {
    match slot {
        None | Some(SlotKind::Next) => Shape::Dead,
        Some(SlotKind::Notice { text, level, .. }) => {
            Shape::Rows(super::notice::rows(text, *level, width))
        }
        Some(SlotKind::Block { id, held: None }) => Shape::Missing(id.unwrap_or(0)),
        Some(SlotKind::Block {
            held: Some(held), ..
        }) => match &held.product {
            Some(Product::Text(text)) => {
                Shape::Segs(text.segs(), held.block.kind == BlockKind::Reasoning)
            }
            Some(Product::Fixed(rows)) => Shape::Fixed(rows),
            None => Shape::Dead,
        },
    }
}

// What one block hands over, with its exchange partner and compaction phase already resolved.
pub(crate) fn of(
    block: &Block,
    paired: Option<&Block>,
    opts: &Opts,
    width: usize,
    phase: Phase,
) -> Product {
    match phase {
        // Only the summary carries the round's frames; the instruction stays the record.
        Phase::Running if block.kind == BlockKind::Assistant => {
            return Product::Fixed(super::compact::running(block, opts, width));
        }
        Phase::Done(_) if block.kind == BlockKind::User => return Product::Fixed(Vec::new()),
        Phase::Done(mark) if block.kind == BlockKind::Assistant => {
            return Product::Fixed(super::compact::done(block, mark, opts, width));
        }
        Phase::Running | Phase::Done(_) | Phase::Off => {}
    }
    match block.kind {
        BlockKind::ToolResult => Product::Fixed(Vec::new()),
        BlockKind::ToolRequest => Product::Fixed(super::card::rows(block, paired, opts, width)),
        BlockKind::User => Product::Fixed(super::user::rows(block, width)),
        BlockKind::Wake => Product::Fixed(super::wake::rows(block.body(), width)),
        BlockKind::Assistant | BlockKind::Reasoning => super::text::product(block, opts),
    }
}

// The open text product takes one more piece: the answer names the segment the run lays again from.
pub fn grow(slot: &mut SlotKind, body: &str) -> Option<usize> {
    let held = slot.held_mut()?;
    let Some(Product::Text(text)) = held.product.as_mut() else {
        return None;
    };
    let from = text.tail_index();
    text.grow(body);
    Some(from)
}

// Merge syntax spans for a newly closed fenced code block into the open text product.
pub fn paint_spans(
    slot: &mut SlotKind,
    value: &serde_json::Value,
    syntax: &crate::ui::tui::theme::Syntax,
) -> Option<usize> {
    let held = slot.held_mut()?;
    let Some(Product::Text(text)) = held.product.as_mut() else {
        return None;
    };
    text.paint_spans(value, syntax)
}
