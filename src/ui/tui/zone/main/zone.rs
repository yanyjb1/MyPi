// The chat zone: the host of history, input and reserved.

use serde_json::Value;

use super::cue::{FromHistory, FromInput};
use super::input::ExitRequest;
use super::{arbitrate, history, input, keys, reserved};
use crate::ui::tui::zone::{
    Claim, Frame, Kind, Local, Memo, Outcome, Shared, TermSize, Zone, ZoneId,
};

// The fallback size before the first resize arrives.
const GUESS: TermSize = TermSize { cols: 80, rows: 24 };

// Every class the three sub-zones consume between them.
const KINDS: &[Kind] = &[
    Kind::Call,
    Kind::Post,
    Kind::Subscribe,
    Kind::Stream,
    Kind::Notice,
];

#[derive(Default)]
pub struct MainZone {
    pub(super) history: history::zone::HistoryZone,
    pub(super) input: input::InputZone,
    pub(super) reserved: reserved::ReservedZone,
    pub(super) keys: keys::Keys,
    pub(super) size: Option<TermSize>,
    pub(super) heights: super::arbitrate::Heights,
    pub(super) shared: Shared,

    // The directory the conversation row last named; a temporary `cd` never touches it.
    session_cwd: Option<String>,
    // Currently attached session id.
    session: Option<i64>,
    // Deferred block focus requested across a branch switch.
    pending_tree_focus: Option<i64>,

    // Bumped whenever any sub-zone's rows would differ.
    rev: u64,

    // The sub-zone revisions this `rev` was minted from.
    seen: (u64, u64, u64),

    // Cached rendered history lines reused when only the input or popup changed.
    history_cache: Option<(
        (u64, u16, u16, crate::ui::tui::theme::Accent),
        Vec<ratatui::text::Line<'static>>,
    )>,
}

impl MainZone {
    // Where the hardware cursor goes, in terminal coordinates.
    fn cursor_position(&self) -> Option<(u16, u16)> {
        super::arbitrate::cursor_position(self)
    }

    fn term(&self) -> TermSize {
        self.size.unwrap_or(GUESS)
    }

    // Sync the working directory across all three panes at once.
    fn apply_cwd(&mut self, path: &str, temporary: bool, fallback: bool) {
        self.history.set_cwd(path);
        self.input.set_cwd(path, temporary, fallback);
        self.reserved.set_cwd(path);
    }

    // Drain every pending typed cue between history and input until both queues empty.
    fn flush(&mut self) {
        loop {
            let from_history = self.history.take_cues();
            let from_input = self.input.take_cues();
            if from_history.is_empty() && from_input.is_empty() {
                self.reserved.set_queued(self.input.queue_len());
                return;
            }
            for cue in from_history {
                match cue {
                    FromHistory::Tick => self.input.on_tick(),
                    FromHistory::Usage => self.input.on_usage(),
                    FromHistory::Busy(on) => self.input.on_busy(on),
                    FromHistory::Mailbox { prefix, suffix } => {
                        self.input.on_mailbox(prefix, suffix);
                    }
                    FromHistory::Cwd { path, temporary } => {
                        self.apply_cwd(&path, temporary, false);
                    }
                }
            }
            for cue in from_input {
                match cue {
                    FromInput::Echo {
                        text,
                        prefix,
                        suffix,
                    } => {
                        self.history
                            .on_echo(&text, prefix.as_deref(), suffix.as_deref());
                    }
                    FromInput::Retract(reason) => self.history.on_retract(&reason),
                    FromInput::Notice { level, text } => self.history.on_notice(level, text),
                    FromInput::CompactStart => self.history.on_compact_start(),
                    FromInput::Cwd(path) => self.apply_cwd(&path, false, false),
                }
            }
        }
    }

    // The conversation's directory, out of the row and the signals that carry it.
    fn read_cwd(&mut self, frame: &Frame) {
        let path = match (frame.kind.as_str(), frame.name.as_str()) {
            ("call", "meta") | ("local", "cwd") | ("post", "meta") => {
                frame.payload.get("cwd").and_then(Value::as_str)
            }
            ("stream", "signal") => frame.payload.get("cwd").and_then(Value::as_str),
            _ => return,
        };
        let Some(path) = path else {
            return;
        };
        let fallback = frame
            .payload
            .get("fallback")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if self.session_cwd.as_deref() == Some(path) && !fallback {
            return;
        }
        self.session_cwd = Some(path.to_string());
        self.apply_cwd(path, false, fallback);
    }
}

impl Zone for MainZone {
    fn bind(&mut self, shared: Shared) {
        self.shared = shared.clone();
        self.keys = keys::Keys::new([history::keys::CLAIMS, input::InputZone::CLAIMS]);
        self.reserved.bind(shared.clone());
        self.history.bind(shared.clone());
        self.input.bind(shared);
    }

    fn draft_moved(&mut self, cwd: &str) {
        self.apply_cwd(cwd, false, false);
    }

    fn draft_cleared(&mut self) {
        self.input.draft_cleared();
    }

    fn draft_cwd(&self) -> Option<String> {
        self.input.draft_cwd()
    }

    fn keys(&self) -> Vec<Claim> {
        let mut out = Vec::new();
        out.extend_from_slice(self.history.claims());
        out.extend_from_slice(self.input.claims());
        out.extend_from_slice(self.reserved.borrowed());
        out
    }

    fn kinds(&self) -> &'static [Kind] {
        KINDS
    }

    fn revision(&self) -> u64 {
        self.rev
    }

    fn anim(&self) -> Option<std::time::Duration> {
        match (self.history.anim(), self.reserved.wait()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn tick(&mut self) -> Vec<Local> {
        self.input.tick_statusline();
        self.reserved.tick();
        self.settle();
        self.history.tick();
        let locals = self.reserved.take_locals();
        self.sync_revision();
        locals
    }

    fn start(&mut self, size: TermSize, memo: &Memo) -> Vec<Local> {
        self.size = Some(size);
        if let Some(cwd) = memo.read("cwd") {
            self.apply_cwd(&cwd, false, false);
        }
        if let Some(model) = memo.read("model") {
            self.input.draft_set_model(&model);
        }
        let mut locals = Vec::new();
        let target_session = memo
            .read("tree.session")
            .and_then(|s| s.parse::<i64>().ok());
        memo.delete("tree.session");
        if let Some(focus) = memo.read("tree.focus") {
            memo.delete("tree.focus");
            if let Ok(block) = focus.parse::<i64>() {
                if let Some(target) = target_session
                    && Some(target) != self.session
                {
                    self.pending_tree_focus = Some(block);
                    locals.push(Local::Attach(target));
                } else {
                    self.history.focus(history::Focus::Block(block));
                }
            }
        } else if let Some(target) = target_session
            && Some(target) != self.session
        {
            locals.push(Local::Attach(target));
        }
        self.input.boot();
        self.flush();
        locals.extend(self.reserved.take_locals());
        self.sync_revision();
        locals
    }

    fn session(&mut self, id: Option<i64>) -> Vec<Local> {
        let size = self.term();
        self.session = id;
        self.session_cwd = None;
        match id {
            Some(id) => {
                self.history.attach(id, size);
                self.input.attach(id, size);
                self.reserved.attach(id, size);
                if let Some(block) = self.pending_tree_focus.take() {
                    self.history.focus(history::Focus::Block(block));
                }
            }
            None => {
                self.pending_tree_focus = None;
                self.history.detach();
                self.input.detach();
                self.reserved.detach();
                self.keys.release();
            }
        }
        self.flush();
        let locals = self.reserved.take_locals();
        self.sync_revision();
        locals
    }

    fn event(&mut self, frame: &Frame) -> Vec<Local> {
        if frame.name == "resized"
            && let Some(size) = TermSize::of(&frame.payload)
        {
            self.size = Some(size);
        }
        if frame.kind == "local" && frame.name == "disconnected" {
            self.sync_revision();
            return vec![Local::Quit];
        }
        self.read_cwd(frame);
        // A message the app put out: the transcript takes it directly.
        if frame.kind == "local"
            && frame.name == "echo"
            && let Some(text) = frame.payload.get("text").and_then(Value::as_str)
        {
            self.history.on_echo(text, None, None);
        }
        if frame.kind == "stream" && frame.name == "signal" {
            if frame.payload.get("signal").and_then(Value::as_str) == Some("rewind")
                && let Some(target) = frame.payload.get("session").and_then(Value::as_i64)
                && Some(target) != self.session
            {
                self.sync_revision();
                return vec![Local::Attach(target)];
            }
            self.input.on_signal(&frame.payload);
        }
        if frame.kind == "post"
            && frame.name == "meta"
            && frame.payload.get("block").is_some()
            && let Some(target) = frame.payload.get("session").and_then(Value::as_i64)
            && Some(target) != self.session
        {
            self.sync_revision();
            return vec![Local::Attach(target)];
        }
        let kind = Kind::of(&frame.kind, &frame.name);
        let size = self.term();
        let local = frame.kind == "local";
        if kind.is_some_and(|kind| self.history.kinds().contains(&kind)) || local {
            self.history.deliver_event(frame, size);
        }
        if kind.is_some_and(|kind| self.input.kinds().contains(&kind)) || local {
            self.input.deliver_event(frame, size);
        }
        if kind.is_some_and(|kind| self.reserved.kinds().contains(&kind)) || local {
            self.reserved.deliver_event(frame, size);
        }
        self.deliver_hires();
        self.flush();
        let locals = self.reserved.take_locals();
        self.sync_revision();
        locals
    }

    fn action(&mut self, action: &crate::ui::tui::action::Action) -> (Outcome, Vec<Local>) {
        if let Some(seat) = self.keys.seat(action) {
            match seat {
                0 => self.history.deliver_action(action),
                1 => self.input.deliver_action(action),
                _ => self.reserved.deliver_action(action),
            };
        }
        let (outcome, mut locals) = self.exits();
        // An edit lands the hand here, not at draw time: its asks must leave with this frame.
        self.deliver_hires();
        locals.extend(self.reserved.take_locals());
        self.flush();
        self.sync_revision();
        (outcome, locals)
    }

    fn render(&mut self) -> Vec<ratatui::text::Line<'static>> {
        let accent = self.shared.palette.get();
        let width = self.term().cols;
        let cache_key = (self.history.revision(), width, self.heights.history, accent);
        let mut out = if self.history.anim().is_none()
            && let Some((key, lines)) = &self.history_cache
            && *key == cache_key
        {
            lines.clone()
        } else {
            let lines = self.history.render_rows(width, accent);
            if self.history.anim().is_none() {
                self.history_cache = Some((cache_key, lines.clone()));
            } else {
                self.history_cache = None;
            }
            lines
        };
        for _ in 0..self.heights.gap {
            out.push(ratatui::text::Line::default());
        }
        out.extend(self.input.render_rows(self.term(), &accent));
        self.reserved.col(self.input.cursor_col);
        out.extend(self.reserved.render_rows(self.term(), &accent));
        out
    }

    fn cursor(&self) -> Option<(u16, u16)> {
        self.cursor_position()
    }
}

impl MainZone {
    // Fold the sub-zones' revisions into one: the app compares only this.
    fn sync_revision(&mut self) {
        let now = (
            self.history.revision(),
            self.input.revision(),
            self.reserved.revision(),
        );
        if now != self.seen {
            self.seen = now;
            self.rev = self.rev.wrapping_add(1);
        }
    }

    fn settle(&mut self) {
        arbitrate::settle(self);
        self.deliver_hires();
        self.flush();
    }

    // Turn the input zone's exits into the app's own asks or one handover.
    fn exits(&mut self) -> (Outcome, Vec<Local>) {
        let mut locals = Vec::new();
        let mut outcome = Outcome::Stay;
        for exit in self.input.take_exits() {
            match exit {
                ExitRequest::OpenTree => {
                    outcome = Outcome::Show {
                        to: ZoneId::Tree,
                        memo: Vec::new(),
                    };
                }
                ExitRequest::OpenResume => {
                    outcome = Outcome::Show {
                        to: ZoneId::Resume,
                        memo: Vec::new(),
                    };
                }
                ExitRequest::OpenHub => {
                    outcome = Outcome::Show {
                        to: ZoneId::Hub,
                        memo: Vec::new(),
                    };
                }
                #[cfg(feature = "figures_in_tui")]
                ExitRequest::OpenFigures => {
                    outcome = Outcome::Show {
                        to: ZoneId::Figures,
                        memo: Vec::new(),
                    };
                }
                ExitRequest::Quit => outcome = Outcome::Quit,
                ExitRequest::New => {
                    self.history.destroy();
                    self.input.blank();
                    locals.push(Local::Detach);
                }
            }
        }
        (outcome, locals)
    }

    // A hand on duty holds the keys; a desk with nobody at it returns them.
    pub(super) fn sync_borrowed(&mut self) {
        let claims = self.reserved.borrowed();
        if claims.is_empty() {
            self.keys.release();
        } else {
            self.keys.lend(claims);
        }
    }

    // The editor asked for a hand: seat it, feed it the text, and let it leave if it is done.
    fn deliver_hires(&mut self) {
        self.seat_hand();
        if let Some(reply) = self.reserved.take_reply() {
            self.input.apply_reply(reply);
        }
        // The reply may have moved the word onto its next level: seat that hand now.
        self.seat_hand();
        let (text, cursor) = self.input.draft();
        self.reserved.text(&text, cursor);
        // A hand whose word is finished goes at once, and its borrowed keys with it.
        self.reserved.settle();
        self.sync_borrowed();
    }

    // One pending hire, if the editor asked for one.
    fn seat_hand(&mut self) {
        let Some(who) = self.input.take_hire() else {
            return;
        };
        self.reserved.hire(who);
    }
}
