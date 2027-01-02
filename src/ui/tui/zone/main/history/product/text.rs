// Text blocks: a block's segments, and the one row a folded chain shows instead.

use std::sync::Arc;

use super::super::local::content::{Block, Kind as BlockKind};
use super::super::row::{Ink, Lead, Row};
use super::super::spans::Spans;
use super::opts::Opts;
use super::products::Product;
use super::segment::{self, Segment};
use crate::ui::tui::theme::fixed;

// A text block's segments: the closed ones, and the open tail an append resumes at. A new piece only re-splits the tail; the closed segments never move again.
#[derive(Default)]
pub struct Text {
    segs: Vec<Segment>,
    // The byte the tail starts at: the point the next append re-splits from.
    tail_from: usize,
    // 1-based line number of `tail_from`, maintained incrementally to avoid recounting newlines.
    tail_line: usize,
    // The block's colors, carried to every segment the splits make.
    spans: Arc<Spans>,
}

impl Text {
    pub fn new(text: &str, spans: Arc<Spans>) -> Text {
        let source: Arc<str> = Arc::from(text);
        let cuts = segment::split_from(&source, 0, 1, Arc::clone(&spans));
        let tail_from = cuts.last().map_or(0, |cut| cut.at);
        let tail_line = cuts.last().map_or(1, |cut| cut.seg.first);
        Text {
            tail_from,
            tail_line,
            segs: cuts.into_iter().map(|cut| cut.seg).collect(),
            spans,
        }
    }

    // One more piece landed: only the open tail is copied and re-split so closed segments never retain older full-block buffers.
    pub fn grow(&mut self, text: &str) {
        if text.len() <= self.tail_from {
            return;
        }
        let tail: Arc<str> = Arc::from(&text[self.tail_from..]);
        let cuts = segment::split_from(&tail, 0, self.tail_line, Arc::clone(&self.spans));
        if cuts.is_empty() {
            return;
        }
        let origin = self.tail_from;
        self.tail_from = origin + cuts.last().map_or(0, |cut| cut.at);
        self.tail_line = cuts.last().map_or(self.tail_line, |cut| cut.seg.first);
        self.segs.truncate(self.tail_index());
        self.segs.extend(cuts.into_iter().map(|cut| cut.seg));
    }

    // Merge newly received spans for a closed fence and refresh affected segments; returns the first segment index to re-lay.
    pub fn paint_spans(
        &mut self,
        value: &serde_json::Value,
        syntax: &crate::ui::tui::theme::Syntax,
    ) -> Option<usize> {
        let first_line = Arc::make_mut(&mut self.spans).merge_value(Some(value), syntax)?;
        let mut touched: Option<usize> = None;
        for (idx, seg) in self.segs.iter_mut().enumerate() {
            seg.spans = Arc::clone(&self.spans);
            if touched.is_none()
                && seg.kind == segment::Kind::Code
                && seg.first + seg.source().lines().count() > first_line
            {
                touched = Some(idx);
            }
        }
        touched.or_else(|| (!self.segs.is_empty()).then_some(0))
    }

    pub fn segs(&self) -> &[Segment] {
        &self.segs
    }

    // The open tail's position: the run lays this piece and everything after it again.
    pub fn tail_index(&self) -> usize {
        self.segs.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }
}

// A text block's product: its segments, or the placeholder of a folded chain.
pub fn product(block: &Block, opts: &Opts) -> Product {
    if block.kind == BlockKind::Reasoning && !opts.thinking {
        return Product::Fixed(vec![Row::text(
            Lead::First,
            opts.placeholder,
            Some(Ink::Fixed(fixed::SYSTEM)),
        )]);
    }
    Product::Text(Text::new(
        block.body(),
        Arc::new(Spans::of(block.memo.as_deref(), opts.syntax)),
    ))
}
