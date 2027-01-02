// The editor: text as `Vec<char>`, an insertion-point cursor, undo, paste markers.

use std::time::Instant;

use super::paste::{self, PasteStore};
use super::separators;
use super::undo::{EditKind, Snapshot, UndoStack};
use crate::ui::tui::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    Motion,
    Content,
}

#[derive(Debug, Clone, Default)]
pub struct Editor {
    chars: Vec<char>,
    cursor: usize,
    undo: UndoStack,
    pastes: PasteStore,
}

impl Editor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_text(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let cursor = chars.len();
        Self {
            chars,
            cursor,
            ..Self::default()
        }
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn chars(&self) -> &[char] {
        &self.chars
    }

    pub fn clear(&mut self) {
        self.chars.clear();
        if self.chars.capacity() > 4096 {
            self.chars.shrink_to(4096);
        }
        self.cursor = 0;
        self.undo.clear();
        self.pastes.clear();
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn expanded_text(&self) -> String {
        self.pastes.expand(&self.text())
    }

    pub fn insert_paste(&mut self, s: &str) -> bool {
        if s.is_empty() {
            return false;
        }
        let normalized = s.replace("\r\n", "\n").replace('\r', "\n");
        if !paste::should_collapse(&normalized) {
            self.insert_str(&normalized);
            return false;
        }
        let line_count = normalized.split('\n').count();
        let char_count = normalized.chars().count();
        let id = self.pastes.add(normalized);
        let marker = PasteStore::marker_text(id, line_count, char_count);
        let need_lead = self
            .chars
            .get(self.cursor.wrapping_sub(1))
            .is_some_and(|c| !c.is_whitespace());
        self.checkpoint(EditKind::Other);
        let mut insert = Vec::with_capacity(marker.len() + 2);
        if need_lead {
            insert.push(' ');
        }
        insert.extend(marker.chars());
        insert.push(' ');
        let added = insert.len();
        self.chars.splice(self.cursor..self.cursor, insert);
        self.cursor += added;
        true
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            chars: self.chars.clone(),
            cursor: self.cursor,
        }
    }

    fn checkpoint(&mut self, kind: EditKind) {
        let chars = &self.chars;
        let cursor = self.cursor;
        self.undo.record_with(kind, Instant::now(), || Snapshot {
            chars: chars.clone(),
            cursor,
        });
    }

    fn restore(&mut self, next: Option<Snapshot>) -> bool {
        let Some(s) = next else {
            return false;
        };
        self.chars = s.chars;
        self.cursor = s.cursor.min(self.chars.len());
        true
    }

    pub fn undo(&mut self) -> bool {
        let cur = self.snapshot();
        let next = self.undo.undo(cur);
        self.restore(next)
    }

    pub fn redo(&mut self) -> bool {
        let cur = self.snapshot();
        let next = self.undo.redo(cur);
        self.restore(next)
    }

    pub fn insert_char(&mut self, c: char) -> Effect {
        self.checkpoint(EditKind::Typing);
        self.insert_char_raw(c);
        Effect::Content
    }

    fn insert_char_raw(&mut self, c: char) {
        self.chars.insert(self.cursor, c);
        self.cursor += 1;
    }

    pub fn insert_str(&mut self, s: &str) -> Effect {
        if s.is_empty() {
            return Effect::Nothing;
        }
        self.checkpoint(EditKind::Other);
        let before = self.chars.len();
        if s.contains('\r') {
            let normalized = s.replace("\r\n", "\n").replace('\r', "\n");
            self.chars
                .splice(self.cursor..self.cursor, normalized.chars());
        } else {
            self.chars.splice(self.cursor..self.cursor, s.chars());
        }
        self.cursor += self.chars.len() - before;
        Effect::Content
    }

    pub fn replace_range(&mut self, from: usize, to: usize, text: &str) -> Effect {
        let len = self.chars.len();
        let from = from.min(len);
        let to = to.min(len).max(from);
        let (from, to) = if from < to && !self.pastes.is_empty() {
            paste::expand_over_markers(&self.chars, from, to)
        } else {
            (from, to)
        };
        self.checkpoint(EditKind::Other);
        let removed = to - from;
        let before = self.chars.len();
        self.chars.splice(from..to, text.chars());
        let added = self.chars.len() + removed - before;
        self.cursor = from + added;
        Effect::Content
    }

    fn delete_span(&mut self, from: usize, to: usize) -> Effect {
        if from >= to {
            return Effect::Nothing;
        }
        let (lo, hi) = if self.pastes.is_empty() {
            (from, to)
        } else {
            paste::expand_over_markers(&self.chars, from, to)
        };
        self.checkpoint(EditKind::Other);
        self.chars.drain(lo..hi);
        self.cursor = lo;
        Effect::Content
    }

    pub fn backspace(&mut self) -> Effect {
        if self.cursor == 0 {
            return Effect::Nothing;
        }
        if !self.pastes.is_empty()
            && let Some(m) = paste::marker_spanning(&self.chars, self.cursor, false, true)
                .or_else(|| paste::marker_spanning(&self.chars, self.cursor - 1, false, true))
        {
            self.checkpoint(EditKind::Other);
            self.chars.drain(m.start..m.end);
            self.cursor = m.start;
            return Effect::Content;
        }
        self.checkpoint(EditKind::Other);
        self.cursor -= 1;
        self.chars.remove(self.cursor);
        Effect::Content
    }

    pub fn delete(&mut self) -> Effect {
        if self.cursor >= self.chars.len() {
            return Effect::Nothing;
        }
        if !self.pastes.is_empty()
            && let Some(m) = paste::marker_spanning(&self.chars, self.cursor, true, false)
        {
            self.checkpoint(EditKind::Other);
            self.chars.drain(m.start..m.end);
            self.cursor = m.start;
            return Effect::Content;
        }
        self.checkpoint(EditKind::Other);
        self.chars.remove(self.cursor);
        Effect::Content
    }

    pub fn delete_word_backward(&mut self) -> Effect {
        let start = self.word_start();
        self.delete_span(start, self.cursor)
    }

    pub fn delete_word_forward(&mut self) -> Effect {
        let mut end = self.run_end();
        while end < self.chars.len()
            && separators::is_hard(self.chars[end])
            && self.chars[end] != '\n'
        {
            end += 1;
        }
        self.delete_span(self.cursor, end)
    }

    pub fn delete_to_line_start(&mut self) -> Effect {
        let start = self.line_start_pos();
        self.delete_span(start, self.cursor)
    }

    pub fn delete_to_line_end(&mut self) -> Effect {
        let end = self.line_end_pos();
        self.delete_span(self.cursor, end)
    }

    fn move_to(&mut self, pos: usize) -> Effect {
        self.cursor = pos;
        self.undo.break_coalescing();
        Effect::Motion
    }

    pub fn left(&mut self) -> Effect {
        if !self.pastes.is_empty()
            && let Some(m) = paste::marker_spanning(&self.chars, self.cursor, false, true)
            && m.end == self.cursor
        {
            return self.move_to(m.start);
        }
        self.move_to(self.cursor.saturating_sub(1))
    }

    pub fn right(&mut self) -> Effect {
        if !self.pastes.is_empty()
            && let Some(m) = paste::marker_spanning(&self.chars, self.cursor, true, false)
            && m.start == self.cursor
        {
            return self.move_to(m.end);
        }
        let next = (self.cursor + 1).min(self.chars.len());
        self.move_to(next)
    }

    pub fn home(&mut self) -> Effect {
        self.move_to(0)
    }

    pub fn end(&mut self) -> Effect {
        self.move_to(self.chars.len())
    }

    pub fn line_home(&mut self) -> Effect {
        self.move_to(self.line_start_pos())
    }

    pub fn line_end(&mut self) -> Effect {
        self.move_to(self.line_end_pos())
    }

    pub fn word_left(&mut self) -> Effect {
        self.move_to(self.word_start())
    }

    pub fn word_right(&mut self) -> Effect {
        let len = self.chars.len();
        let mut at = self.run_end();
        while at < len && separators::is_hard(self.chars[at]) {
            at += 1;
        }
        self.move_to(at)
    }

    fn line_start_pos(&self) -> usize {
        let mut i = self.cursor;
        while i > 0 && self.chars[i - 1] != '\n' {
            i -= 1;
        }
        i
    }

    fn line_end_pos(&self) -> usize {
        let mut i = self.cursor;
        while i < self.chars.len() && self.chars[i] != '\n' {
            i += 1;
        }
        i
    }

    fn word_start(&self) -> usize {
        let mut at = self.cursor;
        while at > 0 && separators::is_hard(self.chars[at - 1]) {
            at -= 1;
        }
        if at > 0 {
            let class = separators::class(self.chars[at - 1]);
            while at > 0 {
                let c = self.chars[at - 1];
                if separators::is_hard(c) || !separators::joins(class, c) {
                    break;
                }
                at -= 1;
            }
        }
        at
    }

    fn run_end(&self) -> usize {
        let len = self.chars.len();
        let mut at = self.cursor;
        if at < len {
            let class = separators::class(self.chars[at]);
            while at < len {
                let c = self.chars[at];
                if separators::is_hard(c) || !separators::joins(class, c) {
                    break;
                }
                at += 1;
            }
        }
        at
    }

    fn move_vertical(
        &mut self,
        wrapped: &text::Wrapped,
        goal_col: &mut Option<usize>,
        down: bool,
    ) -> Effect {
        let (row, col) = wrapped.locate(self.cursor);
        let want = *goal_col.get_or_insert(col);
        let target = if down {
            if row >= wrapped.len().saturating_sub(1) {
                self.chars.len()
            } else {
                wrapped.char_at(row + 1, want)
            }
        } else if row == 0 {
            0
        } else {
            wrapped.char_at(row - 1, want)
        };
        self.move_to(target)
    }

    pub fn up(&mut self, wrapped: &text::Wrapped, goal_col: &mut Option<usize>) -> Effect {
        self.move_vertical(wrapped, goal_col, false)
    }

    pub fn down(&mut self, wrapped: &text::Wrapped, goal_col: &mut Option<usize>) -> Effect {
        self.move_vertical(wrapped, goal_col, true)
    }
}
