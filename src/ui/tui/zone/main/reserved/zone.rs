// The desk: one temp hand at a time, its frozen report, its keys, its rows.

use ratatui::text::{Line, Span};
use serde_json::{Value, json};

use super::hand::{Hand, IDLE_ROWS, MAX_ROWS, Report};
use super::hands;
use super::pools::Pools;
use crate::ui::tui::action::Action;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::{Accent, Syntax};
use crate::ui::tui::zone::main::desk::{AuditAsk, Hire, MemoAsk, Reply};
use crate::ui::tui::zone::main::input::Currency;
use crate::ui::tui::zone::main::pane::Pane;
use crate::ui::tui::zone::main::val::Val;
use crate::ui::tui::zone::{Claim, Frame, Kind, Local, Shared, TermSize};

const KINDS: &[Kind] = &[Kind::Call, Kind::Post, Kind::Stream];

// The desk.
#[derive(Default)]
pub struct ReservedZone {
    completion: hands::completion::CompletionService,
    usage: hands::usage::UsagePanel,
    memo: hands::memo::MemoHand,
    audit: hands::audit::AuditHand,
    shared: Shared,
    session: Option<i64>,
    on_duty: Option<Hire>,
    report: Option<Report>,
    want: u16,
    reply: Option<Reply>,
    cwd: String,
    queued: usize,
    locals: Vec<Local>,
    rev: u64,
}

impl ReservedZone {
    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }

    fn memo_ask(&self, ask: &MemoAsk) {
        let (door, op) = match ask {
            MemoAsk::List => ("call", "list"),
            MemoAsk::History { .. } => ("call", "history"),
            MemoAsk::Add { .. } => ("post", "add"),
            MemoAsk::Mod { .. } => ("post", "mod"),
            MemoAsk::Del { .. } => ("post", "del"),
        };
        let mut frame = json!({"session": self.session, "op": op, "scope": ask.scope().as_str()});
        match ask {
            MemoAsk::History { name, .. } | MemoAsk::Del { name, .. } => {
                frame["name"] = json!(name);
            }
            MemoAsk::Add { name, content, .. } | MemoAsk::Mod { name, content, .. } => {
                frame["name"] = json!(name);
                frame["content"] = json!(content);
            }
            MemoAsk::List => {}
        }
        self.shared.mail.send(Frame::new(door, "memo", frame));
    }

    fn open_memo(&mut self, ask: &MemoAsk) {
        self.memo.ask(ask);
        if !matches!(ask, MemoAsk::List) {
            self.memo_ask(&MemoAsk::List);
        }
        self.memo_ask(ask);
    }

    fn active(&mut self) -> Option<&mut dyn Hand> {
        match self.on_duty.as_ref()? {
            Hire::Completion => Some(&mut self.completion),
            Hire::Usage => Some(&mut self.usage),
            Hire::Memo(_) => Some(&mut self.memo),
            Hire::Audit(_) => Some(&mut self.audit),
        }
    }

    // One key, when a hand is on duty. A hand that answers hands its reply to the editor.
    fn act(&mut self, a: &Action) -> bool {
        let Action::Key(key) = a else {
            return false;
        };
        let Some(hand) = self.active() else {
            return false;
        };
        if let Some(reply) = hand.on_key(key) {
            self.reply = Some(reply);
        }
        self.drain_memo();
        self.drain_audit();
        true
    }

    // Call a hand in. Whoever is on duty leaves first; the name pools are asked every time.
    pub fn hire(&mut self, who: Hire) {
        // An active approval panel is never preempted by completion or info panels; new approvals queue behind it.
        if matches!(self.on_duty, Some(Hire::Audit(_))) {
            if let Hire::Audit(ask) = who {
                self.audit.push(ask);
                self.bump();
            }
            return;
        }
        // A second memo ask lands in the hand on duty: its frozen height never moves.
        if let (Some(Hire::Memo(_)), Hire::Memo(ask)) = (&self.on_duty, &who) {
            self.open_memo(ask);
            return;
        }
        if self.on_duty.as_ref() == Some(&who) {
            return;
        }
        if let Some(hand) = self.active() {
            hand.left();
        }
        self.on_duty = Some(who.clone());
        self.report = None;
        match &who {
            Hire::Completion => {
                self.shared.mail.send(Frame::new(
                    "call",
                    "pools",
                    json!({"session": self.session, "cwd": self.cwd}),
                ));
            }
            Hire::Usage => {
                if let Some(session) = self.session {
                    self.shared
                        .mail
                        .send(Frame::new("call", "usage", json!({"session": session})));
                }
                self.shared.mail.send(Frame::new(
                    "call",
                    "config",
                    json!({"key": hands::usage::ALIGN_KEY}),
                ));
            }
            Hire::Memo(ask) => self.open_memo(ask),
            Hire::Audit(ask) => self.audit.push(ask.clone()),
        }
        let cwd = self.cwd.clone();
        if let Some(hand) = self.active() {
            hand.arrived();
            hand.place(&cwd);
        }
        self.bump();
    }

    pub fn text(&mut self, text: &str, cursor: usize) {
        if let Some(hand) = self.active() {
            hand.text(text, cursor);
        }
    }

    pub fn col(&mut self, col: u16) {
        if let Some(hand) = self.active() {
            hand.col(col);
        }
    }

    fn idle_row(&self, accent: &Accent) -> Line<'static> {
        if self.queued == 0 {
            return Line::from("");
        }
        let noun = if self.queued == 1 {
            "message"
        } else {
            "messages"
        };
        Line::from(vec![
            accent.span(format!("{} {noun} queued", self.queued)),
            Span::raw(", alt+up to edit."),
        ])
    }

    pub fn take_reply(&mut self) -> Option<Reply> {
        self.reply.take()
    }

    pub fn take_locals(&mut self) -> Vec<Local> {
        std::mem::take(&mut self.locals)
    }

    fn drain_memo(&mut self) {
        for out in self.memo.drain() {
            match out {
                hands::memo::Out::Ask(ask) => self.memo_ask(&ask),
                hands::memo::Out::Copy(text) => self.locals.push(Local::Copy(text)),
            }
        }
    }

    fn drain_audit(&mut self) {
        let Some(session) = self.session else {
            return;
        };
        for out in self.audit.drain() {
            match out {
                hands::audit::Out::Decide {
                    id,
                    decision,
                    reason,
                } => {
                    let mut payload =
                        json!({"session": session, "id": id, "decision": decision});
                    if let Some(reason) = reason {
                        payload["reason"] = json!(reason);
                    }
                    self.shared.mail.send(Frame::new("post", "audit", payload));
                }
            }
        }
    }

    // Frame start: drop a hand that left, take the report of a fresh one.
    pub(in crate::ui::tui::zone::main) fn settle(&mut self) {
        let before = (self.on_duty.clone(), self.report.is_some());
        let need_report = self.report.is_none();
        if let Some(hand) = self.active() {
            if !hand.stays() {
                hand.left();
                self.on_duty = None;
                self.report = None;
            } else if need_report && hand.ready() {
                self.report = Some(hand.report());
            }
        }
        if before != (self.on_duty.clone(), self.report.is_some()) {
            self.bump();
        }
    }

    // Idle: one blank row. On duty: the hand's own rows, padded to what it was given.
    pub fn render_rows(&mut self, term: TermSize, accent: &Accent) -> Vec<Line<'static>> {
        let rows = usize::from(self.want.max(IDLE_ROWS));
        let Some(hand) = self.active() else {
            return vec![self.idle_row(accent)];
        };
        let mut out = hand.draw(term.cols, rows as u16, accent);
        out.resize(rows, Line::default());
        out
    }

    fn reset_session(&mut self, session: Option<i64>) {
        self.session = session;
        self.on_duty = None;
        self.report = None;
        self.reply = None;
        self.want = 0;
        self.memo = hands::memo::MemoHand::default();
        self.usage.reset();
        self.audit.reset();
        self.bump();
    }
}

impl ReservedZone {
    pub(in crate::ui::tui::zone::main) fn kinds(&self) -> &'static [Kind] {
        KINDS
    }

    pub(in crate::ui::tui::zone::main) fn revision(&self) -> u64 {
        self.rev
    }

    pub(in crate::ui::tui::zone::main) fn borrowed(&self) -> &'static [Claim] {
        if matches!(self.on_duty, Some(Hire::Audit(_))) {
            return self.audit.keys();
        }
        self.report.map(|r| r.keys).unwrap_or(&[])
    }

    pub(in crate::ui::tui::zone::main) fn deliver_event(&mut self, frame: &Frame, _size: TermSize) {
        match (frame.kind.as_str(), frame.name.as_str()) {
            ("call", "pools") => {
                let pools = Pools::of(&frame.payload);
                if let Some(hand) = self.active() {
                    hand.pools(&pools);
                }
            }
            ("call", "usage") => {
                for key in self.usage.take(&frame.payload) {
                    self.shared
                        .mail
                        .send(Frame::new("call", "config", json!({"key": key})));
                }
            }
            ("call", "memo") => {
                self.memo.read(&frame.payload);
                self.drain_memo();
            }
            ("post", "memo") => {
                self.memo.wrote(&frame.payload);
                self.drain_memo();
            }
            ("call", "config") => self.read_config(&frame.payload),
            ("stream", "signal") => self.read_signal(&frame.payload),
            _ => {}
        }
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn deliver_action(&mut self, a: &Action) -> bool {
        self.settle();
        let consumed = self.act(a);
        self.bump();
        consumed
    }

    pub(in crate::ui::tui::zone::main) fn attach(&mut self, session: i64, _size: TermSize) {
        self.reset_session(Some(session));
    }

    pub(in crate::ui::tui::zone::main) fn detach(&mut self) {
        if let Some(hand) = self.active() {
            hand.left();
        }
        self.reset_session(None);
    }

    fn read_signal(&mut self, content: &Value) {
        match content.opt_str("signal") {
            Some("audit") => {
                let Some(id) = content.opt_str("id") else {
                    return;
                };
                let tool = content.opt_str("tool").unwrap_or("shell").to_string();
                let reasons = content.opt_str("reasons").unwrap_or("").to_string();
                let detail = content.opt_str("detail").unwrap_or("").to_string();
                let patterns = content
                    .get("patterns")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let spans = parse_spans(content.get("spans"));
                self.hire(Hire::Audit(AuditAsk {
                    id: id.to_string(),
                    tool,
                    reasons,
                    detail,
                    patterns,
                    spans,
                }));
            }
            Some("audit_done") => {
                if let Some(id) = content.opt_str("id") {
                    self.audit.done(id);
                }
            }
            _ => {}
        }
    }

    fn read_config(&mut self, content: &Value) {
        let Some(key) = content.opt_str("key") else {
            return;
        };
        let value = content.get("value");
        let text = value.and_then(Value::as_str);
        match key {
            hands::usage::ALIGN_KEY => {
                if let Some(align) = text.and_then(hands::render::Align::parse) {
                    self.usage.set_align(align);
                }
            }
            Lang::KEY => {
                if let Some(lang) = text.and_then(Lang::parse) {
                    self.usage.set_lang(lang);
                    self.completion.set_lang(lang);
                    self.memo.set_lang(lang);
                }
            }
            "config.ui.tui.fx.currency" => {
                if let Some(currency) = text.and_then(Currency::parse) {
                    self.usage.set_currency(currency);
                }
            }
            "config.server.platform.home" => {
                if let Some(path) = text {
                    self.completion.set_home(path);
                }
            }
            "config.ui.tui.theme.syntax" => {
                if let Some(path) = text {
                    self.audit
                        .set_syntax(Syntax::load(std::path::Path::new(path)));
                }
            }
            _ => {
                if let Some(address) = key.strip_prefix("models.model.")
                    && let Some(entry) = value
                {
                    self.usage.display(address, entry);
                    self.completion.set_model_entry(entry);
                }
            }
        }
    }

    pub(in crate::ui::tui::zone::main) fn set_cwd(&mut self, path: &str) {
        if self.cwd == path {
            return;
        }
        self.cwd.clear();
        self.cwd.push_str(path);
        let cwd = self.cwd.clone();
        if let Some(hand) = self.active() {
            hand.place(&cwd);
        }
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn set_queued(&mut self, count: usize) {
        if self.queued != count {
            self.queued = count;
            self.bump();
        }
    }

    pub(in crate::ui::tui::zone::main) fn bind(&mut self, shared: Shared) {
        self.shared = shared;
    }
}

fn parse_spans(raw: Option<&Value>) -> Vec<(usize, usize, usize, String)> {
    let items = raw.and_then(|v| v.as_array().or_else(|| v.get("spans")?.as_array()));
    let mut out = Vec::new();
    for item in items.into_iter().flatten() {
        let Some([line, from, to, ink]) = item.as_array().map(Vec::as_slice) else {
            continue;
        };
        let (Some(line), Some(from), Some(to), Some(ink)) = (
            line.as_u64().and_then(|n| usize::try_from(n).ok()),
            from.as_u64().and_then(|n| usize::try_from(n).ok()),
            to.as_u64().and_then(|n| usize::try_from(n).ok()),
            ink.as_str(),
        ) else {
            continue;
        };
        out.push((line, from, to, ink.to_string()));
    }
    out
}

impl Pane for ReservedZone {
    fn request_height(&mut self, _term: TermSize) -> u16 {
        match self.report {
            Some(report) => report.rows.min(MAX_ROWS),
            None => IDLE_ROWS,
        }
    }

    fn assign(&mut self, _term: TermSize, rows: u16) {
        let want = rows.max(IDLE_ROWS);
        if self.want != want {
            self.want = want;
            self.bump();
        }
    }
}
