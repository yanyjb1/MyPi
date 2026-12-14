// The input zone: what it holds, and the pane contract it answers.

use std::collections::VecDeque;
use std::time::Instant;

use serde_json::{Value, json};

use super::super::desk::Hire;
use super::super::geometry;
use super::super::pane::Pane;
use super::ctx::{Ctx, Data};
use super::editor::{Editor, History};
use super::exit::ExitRequest;
use super::frame::DEFAULT_MODEL_KEY;
use super::hook::Hook;
use super::notice::Notice;
use super::queue::Queue;
use super::render;
use super::semantics;
use super::statusline::{StatusLine, StatusTheme};
use super::submit::Waiting;
use crate::ui::tui::action::Action;
use crate::ui::tui::text::{self, Wrapped};
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::main::val::Val;
use crate::ui::tui::zone::{Claim, Frame, Kind, Shared, Shout, TermSize, name};

pub struct InputZone {
    pub(super) shared: Shared,
    pub scroll: usize,
    pub rows: u16,
    pub editor: Editor,
    pub history: History,
    pub finished: bool,
    pub hang: bool,
    pub(super) pending_hire: Option<Hire>,
    pub goal_col: Option<usize>,
    pub(super) pending_exits: Vec<ExitRequest>,
    pub(super) queue: Queue,
    pub(super) in_flight: Option<String>,
    pub(super) pending_open: Option<(Option<String>, Option<String>, String, String)>,
    pub(super) prepare_pending: bool,
    pub(super) esc_armed: Option<Instant>,
    pub(super) enter_armed: Option<Instant>,
    pub(super) pending_notice: VecDeque<Waiting>,
    pub cursor_col: u16,
    pub cursor_row: u16,
    pub statusline: StatusLine,
    pub(super) session: Option<i64>,
    pub(super) booted: bool,
    pub(super) term: TermSize,
    pub(super) data: Data,
    pub(super) focused: bool,
    pub(super) hook: Hook,
    pub(super) shouts: Vec<Shout>,
    rev: u64,
    view: Wrapped,
    view_key: (usize, u64),
    pub(super) wrap_gen: u64,
}

impl Default for InputZone {
    fn default() -> Self {
        Self {
            shared: Shared::default(),
            scroll: 0,
            rows: 0,
            editor: Editor::new(),
            history: History::default(),
            finished: true,
            hang: false,
            pending_hire: None,
            goal_col: None,
            pending_exits: Vec::new(),
            queue: Queue::default(),
            in_flight: None,
            pending_open: None,
            prepare_pending: true,
            esc_armed: None,
            enter_armed: None,
            pending_notice: VecDeque::new(),
            cursor_col: geometry::BORDER_COLS as u16,
            cursor_row: 1,
            statusline: StatusLine::new(),
            session: None,
            booted: false,
            term: TermSize { cols: 80, rows: 24 },
            data: Data::default(),
            focused: true,
            hook: Hook::new(),
            shouts: Vec::new(),
            rev: 0,
            view: Wrapped::default(),
            view_key: (0, 0),
            wrap_gen: 0,
        }
    }
}

impl InputZone {
    pub const CLAIMS: &'static [Claim] = super::claim::CLAIMS;

    pub fn take_hire(&mut self) -> Option<Hire> {
        self.pending_hire.take()
    }

    pub fn take_exits(&mut self) -> Vec<ExitRequest> {
        std::mem::take(&mut self.pending_exits)
    }

    pub(in crate::ui::tui::zone::main) fn bind(&mut self, shared: Shared) {
        self.shared = shared;
    }

    pub fn draft_moved(&mut self, cwd: &str) {
        let shown = self.data.cwd == cwd && !self.data.temporary;
        self.data.cwd.clear();
        self.data.cwd.push_str(cwd);
        self.data.temporary = false;
        if !shown {
            self.shouts.push(Shout::new(
                name::CWD,
                json!({"path": cwd, "temporary": false}),
            ));
        }
    }

    pub fn draft_cleared(&mut self) {
        self.data.turn();
    }

    pub fn draft_cwd(&self) -> Option<String> {
        (!self.data.cwd.is_empty()).then(|| self.data.cwd.clone())
    }

    pub fn draft_set_model(&mut self, model: &str) {
        self.model(model);
    }

    pub(super) fn want(&self, key: &str) {
        self.shared
            .mail
            .send(Frame::new("call", "config", json!({"key": key})));
    }

    fn ask_session(&self, name: &str) {
        if let Some(session) = self.session {
            self.shared
                .mail
                .send(Frame::new("call", name, json!({"session": session})));
        }
    }

    pub fn tick_statusline(&mut self) {
        let ctx = Ctx { data: &self.data };
        if self.statusline.tick(&ctx) {
            self.bump();
        }
    }

    pub(super) fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
        self.hook
            .observe(self.data.busy, self.focused, self.data.name.as_deref());
    }

    fn act(&mut self, a: &Action) -> bool {
        let key = match a {
            Action::Key(key) => *key,
            Action::Paste(text) => {
                self.enter_armed = None;
                let consumed = self.apply(&semantics::Intent::Paste(text.clone()), None);
                return self.edited(consumed);
            }
            Action::ScrollUp { .. } | Action::ScrollDown { .. } => return false,
        };
        let intent = semantics::translate(key);
        if matches!(intent, semantics::Intent::None) {
            return false;
        }
        if !matches!(intent, semantics::Intent::Submit) {
            self.enter_armed = None;
        }
        let wrapped =
            matches!(intent, semantics::Intent::Up | semantics::Intent::Down).then(|| {
                self.ensure_view(self.term.cols);
                self.view.clone()
            });
        let consumed = self.apply(&intent, wrapped.as_ref());
        self.edited(consumed)
    }

    pub fn draft(&self) -> (String, usize) {
        (self.editor.text(), self.editor.cursor())
    }

    fn ensure_view(&mut self, cols: u16) {
        let key = (usize::from(cols.max(1)), self.wrap_gen);
        if self.view_key != key {
            self.view = text::wrap(&self.editor.text(), geometry::inner_width(cols));
            self.view_key = key;
        }
    }

    fn notify(&mut self, event: &str, content: &Value) {
        let ctx = Ctx { data: &self.data };
        self.statusline.on_event(event, content, &ctx);
    }

    pub(in crate::ui::tui::zone::main) fn claims(&self) -> &'static [Claim] {
        Self::CLAIMS
    }

    pub(in crate::ui::tui::zone::main) fn kinds(&self) -> &'static [Kind] {
        &[Kind::Call, Kind::Post, Kind::Subscribe]
    }

    pub(in crate::ui::tui::zone::main) fn revision(&self) -> u64 {
        self.rev
    }

    pub(in crate::ui::tui::zone::main) fn deliver_event(&mut self, frame: &Frame, size: TermSize) {
        self.term = size;
        self.read_frame(frame);
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn deliver_action(&mut self, a: &Action) -> bool {
        let consumed = self.act(a);
        self.bump();
        consumed
    }

    pub(in crate::ui::tui::zone::main) fn attach(&mut self, session: i64, _size: TermSize) {
        self.data.turn();
        self.session = Some(session);
        self.prepare_pending = false;
        self.queue.clear();
        self.in_flight = None;
        self.pending_notice.clear();
        if let Some((prefix, skill, text, effort)) = self.pending_open.take() {
            self.dispatch_submit(session, prefix, skill, text, effort);
        }
        self.ask_session("meta");
        self.ask_session("usage");
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn detach(&mut self) {
        self.session = None;
        self.data.turn();
        self.prepare_pending = false;
        self.blank();
        self.want(DEFAULT_MODEL_KEY);
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn blank(&mut self) {
        self.pending_exits.clear();
        self.pending_hire = None;
        self.hang = false;
        self.esc_armed = None;
        self.enter_armed = None;
        self.editor.clear();
        self.wrap_gen = self.wrap_gen.wrapping_add(1);
        self.history.exit();
        self.finished = true;
        self.scroll = 0;
        self.queue.clear();
        self.in_flight = None;
        self.pending_notice.clear();
    }

    pub(in crate::ui::tui::zone::main) fn take_shouts(&mut self) -> Vec<Shout> {
        std::mem::take(&mut self.shouts)
    }

    pub(in crate::ui::tui::zone::main) fn hear(&mut self, event: &str, content: &Value) {
        match event {
            name::CWD => {
                if let Some(path) = content.opt_str("path") {
                    self.data.cwd.clear();
                    self.data.cwd.push_str(path);
                    if let Some(temporary) = content.get("temporary").and_then(Value::as_bool) {
                        self.data.temporary = temporary;
                    }
                    if content.bool("fallback") {
                        self.say(&Notice::CwdFallback);
                    }
                    self.notify(event, content);
                }
            }
            name::USAGE => self.ask_session("usage"),
            name::TICK => self.notify(event, content),
            name::BUSY => {
                self.data.busy = content.bool("on");
                if !self.data.busy {
                    self.enter_armed = None;
                    self.ask_session("usage");
                }
                self.notify(event, content);
            }
            name::MAILBOX => self.opened(),
            name::SIGNAL => {
                if let Some(address) = content.opt_str("model") {
                    self.model(address);
                }
                if let Some(name) = content.get("name") {
                    self.data.name = name.as_str().map(str::to_string);
                }
            }
            _ => {}
        }
        self.bump();
    }

    pub fn render_rows(
        &mut self,
        term: TermSize,
        accent: &Accent,
    ) -> Vec<ratatui::text::Line<'static>> {
        self.term = term;
        let term_w = term.cols.max(1);
        self.ensure_view(term_w);
        let (cursor_row, cursor_col) = self.view.locate(self.editor.cursor());
        let container_rows = usize::from(self.rows.max(2));
        self.scroll =
            geometry::adjust_scroll(self.scroll, self.view.len(), container_rows, cursor_row);
        let status_line = {
            let ctx = Ctx { data: &self.data };
            self.statusline
                .render(&StatusTheme::new(*accent), term_w, &ctx)
        };
        let drawn = render::render(
            &render::Spec {
                status_line,
                wrapped: &self.view,
                starts: self.scroll,
                container_rows,
                cursor_row,
                cursor_col,
                term_w,
            },
            accent,
        );
        self.cursor_col = drawn.cursor_col as u16;
        self.cursor_row = drawn.cursor_row as u16;
        drawn.lines
    }
}

impl Pane for InputZone {
    fn request_height(&mut self, term: TermSize) -> u16 {
        self.ensure_view(term.cols);
        geometry::container_height(term.rows, self.view.len())
            .try_into()
            .unwrap_or(u16::MAX)
    }

    fn assign(&mut self, term: TermSize, rows: u16) {
        self.term = term;
        if self.rows != rows {
            self.rows = rows;
            self.bump();
        }
    }
}
