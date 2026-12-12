// Undo/redo: consecutive single-character inserts coalesce into one step, everything else is its own.

use std::time::{Duration, Instant};

// Typing coalesce window: a longer gap splits into two independent undo steps.
pub const COALESCE_WINDOW: Duration = Duration::from_millis(900);

// Undo stack capacity, so a long session cannot keep growing unbounded.
pub const CAPACITY: usize = 64;

// One editor snapshot: text and cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub chars: Vec<char>,
    pub cursor: usize,
}

// The kind of one edit step, which decides whether it merges with the previous one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    // Consecutive single-character input, mergeable.
    Typing,
    // Everything else: deletion, paste, newline, bulk edits, not mergeable.
    Other,
}

#[derive(Debug, Clone, Default)]
pub struct UndoStack {
    // Undo stack: the last item is the state before the most recent edit.
    undo: Vec<Snapshot>,
    // Redo stack.
    redo: Vec<Snapshot>,
    // Kind of the previous edit, for merge decisions.
    last_kind: Option<EditKind>,
    // When the previous edit happened, for the time gate.
    last_at: Option<Instant>,
}

impl UndoStack {
    pub fn new() -> Self {
        Self::default()
    }

    // Call before an edit: pushes the current state, unless it merges into the previous Typing step.
    pub fn record(&mut self, before: Snapshot, kind: EditKind, now: Instant) {
        let coalesce = kind == EditKind::Typing
            && self.last_kind == Some(EditKind::Typing)
            && self
                .last_at
                .is_some_and(|t| now.duration_since(t) < COALESCE_WINDOW);

        self.last_kind = Some(kind);
        self.last_at = Some(now);

        if coalesce {
            self.redo.clear();
            return;
        }

        self.undo.push(before);
        if self.undo.len() > CAPACITY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    // Undo: `current` is the present state; returns the state to restore, or `None` to undo no further.
    pub fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let prev = self.undo.pop()?;
        self.redo.push(current);
        self.break_coalescing();
        Some(prev)
    }

    // Redo: returns the state to restore.
    pub fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        self.break_coalescing();
        Some(next)
    }

    // Break merging: the next edit becomes its own step, after a cursor move for instance.
    pub fn break_coalescing(&mut self) {
        self.last_kind = None;
        self.last_at = None;
    }

    // Clear, e.g. when the editor resets after submission.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.break_coalescing();
    }
}
