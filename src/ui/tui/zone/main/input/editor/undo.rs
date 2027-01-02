// Undo/redo: consecutive single-character inserts coalesce into one step, everything else is its own.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const COALESCE_WINDOW: Duration = Duration::from_millis(900);
pub const CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub chars: Vec<char>,
    pub cursor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    Typing,
    Other,
}

#[derive(Debug, Clone, Default)]
pub struct UndoStack {
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    last_kind: Option<EditKind>,
    last_at: Option<Instant>,
}

impl UndoStack {
    pub fn record_with(&mut self, kind: EditKind, now: Instant, make: impl FnOnce() -> Snapshot) {
        let coalesce = kind == EditKind::Typing
            && self.last_kind == Some(EditKind::Typing)
            && self
                .last_at
                .is_some_and(|t| now.duration_since(t) < COALESCE_WINDOW);
        self.last_kind = Some(kind);
        self.last_at = Some(now);
        self.redo.clear();
        if coalesce {
            return;
        }
        self.undo.push_back(make());
        if self.undo.len() > CAPACITY {
            self.undo.pop_front();
        }
    }

    pub fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let prev = self.undo.pop_back()?;
        self.redo.push(current);
        self.break_coalescing();
        Some(prev)
    }

    pub fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let next = self.redo.pop()?;
        self.undo.push_back(current);
        self.break_coalescing();
        Some(next)
    }

    pub fn break_coalescing(&mut self) {
        self.last_kind = None;
        self.last_at = None;
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.undo.shrink_to_fit();
        self.redo.clear();
        self.redo.shrink_to_fit();
        self.break_coalescing();
    }
}
