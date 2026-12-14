// One intent, applied: the editor, the history ring, and what an edit settles.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use serde_json::json;

use super::super::desk::{Hire, Reply};
use super::command;
use super::editor::{Editor, Effect};
use super::exit::ExitRequest;
use super::semantics;
use super::zone::InputZone;
use crate::ui::tui::text::Wrapped;
use crate::ui::tui::zone::{Frame, Shout, name};

const ESC_DOUBLE: Duration = Duration::from_millis(400);

static EMPTY_WRAPPED: LazyLock<Wrapped> = LazyLock::new(|| crate::ui::tui::text::wrap("", 1));

impl InputZone {
    pub(super) fn apply(&mut self, intent: &semantics::Intent, wrapped: Option<&Wrapped>) -> bool {
        use semantics::Intent as I;
        let w = wrapped.unwrap_or(&EMPTY_WRAPPED);
        let mut self_managed = false;
        let eff = match intent {
            I::Submit => return self.enter(),
            I::Insert(c) => self.editor.insert_char(*c),
            I::Paste(s) => {
                let before = self.editor.len();
                let _ = self.editor.insert_paste(s);
                if self.editor.len() != before {
                    Effect::Content
                } else {
                    Effect::Nothing
                }
            }
            I::Newline => self.editor.insert_str("\n"),
            I::Backspace => self.editor.backspace(),
            I::Delete => self.editor.delete(),
            I::Left => self.editor.left(),
            I::Right => self.editor.right(),
            I::Up if !self.editor.text().contains('\n') || self.history.browsing() => {
                if self.finished || self.history.browsing() {
                    if let Some(text) = self.history.previous(&self.editor.text()) {
                        self.editor = Editor::from_text(&text);
                    }
                    return true;
                }
                Effect::Nothing
            }
            I::Up => self.editor.up(w, &mut self.goal_col),
            I::Down if self.history.browsing() => {
                if let Some(text) = self.history.next_entry() {
                    self.editor = Editor::from_text(&text);
                }
                return true;
            }
            I::Down => self.editor.down(w, &mut self.goal_col),
            I::LineHome => self.editor.line_home(),
            I::LineEnd => self.editor.line_end(),
            I::DocHome => self.editor.home(),
            I::DocEnd => self.editor.end(),
            I::WordLeft => self.editor.word_left(),
            I::WordRight => self.editor.word_right(),
            I::DeleteWordBackward => self.editor.delete_word_backward(),
            I::DeleteWordForward => self.editor.delete_word_forward(),
            I::DeleteToLineStart => self.editor.delete_to_line_start(),
            I::DeleteToLineEnd => self.editor.delete_to_line_end(),
            I::Undo => {
                self.editor.undo();
                Effect::Content
            }
            I::Redo => {
                self.editor.redo();
                Effect::Content
            }
            I::TakeBack => {
                let Some(session) = self.session else {
                    return false;
                };
                let (taken, letter) = self.queue.pop(session);
                if let Some(letter) = letter {
                    self.shared.mail.send(letter);
                }
                self.shouts
                    .push(Shout::new(name::QUEUE, json!({"count": self.queue.len()})));
                match taken {
                    Some(msg) => {
                        let sep = if self.editor.is_empty() { "" } else { "\n" };
                        self.editor
                            .replace_range(0, 0, &format!("{}{sep}", msg.text));
                        Effect::Content
                    }
                    None => Effect::Nothing,
                }
            }
            I::ClearInput => {
                self.editor.clear();
                self.history.exit();
                self.finished = true;
                self_managed = true;
                Effect::Content
            }
            I::CycleEffort => {
                if self.data.takes_effort() {
                    let rungs: Vec<&str> = std::iter::once("auto")
                        .chain(self.data.efforts.iter().map(String::as_str))
                        .collect();
                    let at = rungs
                        .iter()
                        .position(|r| *r == self.data.effort.as_str())
                        .unwrap_or(0);
                    let next = rungs[(at + 1) % rungs.len()].to_string();
                    self.data.effort = next.clone();
                    if let Some(session) = self.session {
                        self.shared.mail.send(Frame::new(
                            "post",
                            "meta",
                            json!({
                                "name": "effort",
                                "content": {"session": session, "effort": next},
                            }),
                        ));
                    }
                }
                Effect::Nothing
            }
            I::Esc => {
                self.enter_armed = None;
                if let Some(session) = self.session {
                    self.shared.mail.send(Frame::new(
                        "post",
                        "interrupt",
                        json!({"session": session}),
                    ));
                }
                if self
                    .esc_armed
                    .take()
                    .is_some_and(|at| at.elapsed() < ESC_DOUBLE)
                {
                    self.pending_exits.push(ExitRequest::OpenTree);
                } else {
                    self.esc_armed = Some(Instant::now());
                }
                return true;
            }
            #[cfg(feature = "figures_in_tui")]
            I::OpenFigures => {
                self.pending_exits.push(ExitRequest::OpenFigures);
                self_managed = true;
                Effect::Nothing
            }
            I::None => Effect::Nothing,
        };
        if matches!(eff, Effect::Nothing) {
            return false;
        }
        if matches!(eff, Effect::Content) {
            if !self_managed {
                self.finished = false;
            }
            self.history.exit();
        }
        true
    }

    pub fn prefill(&mut self, text: &str) {
        if !text.is_empty() && self.editor.is_empty() {
            self.editor = Editor::from_text(text);
            self.finished = false;
            self.wrap_gen = self.wrap_gen.wrapping_add(1);
            self.history.exit();
        }
    }

    pub fn apply_reply(&mut self, reply: Reply) {
        let Reply::Replace { from, to, text } = reply;
        self.editor.replace_range(from, to, &text);
        self.finished = false;
        self.edited(true);
    }

    pub(super) fn edited(&mut self, consumed: bool) -> bool {
        self.wrap_gen = self.wrap_gen.wrapping_add(1);
        self.bump();
        let text = self.editor.text();
        let cursor = self.editor.cursor();
        let before: String = text.chars().take(cursor).collect();
        let (_, word) = command::word(&text, cursor);
        self.hang = command::wants(&before, &word);
        if self.hang {
            self.pending_hire = Some(Hire::Completion);
        }
        consumed
    }
}
