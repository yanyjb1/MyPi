// The history zone: what it holds, and the pane contract it answers.

use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use ratatui::text::Line;
use serde_json::Value;

use super::Val;
use super::focus::Target;
use super::live::{Ask, Pin};
use super::local::content::{Block, Kind as BlockKind};
use super::local::sequence::Seq;
use super::local::slot::{Level, Life};
use super::prefetch::{Draw, Run, Start};
use super::product::{Opts, Task, TodoPanel};
use super::{banner, keys, wire};
use crate::ui::tui::lang::Lang;

use super::super::pane::Pane;
use crate::ui::tui::TodoFold;
use crate::ui::tui::action::Action;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::zone::{Claim, Frame, Kind, Shared, Shout, Structure, TermSize, name};

// The classes the zone reads.
const KINDS: &[Kind] = &[Kind::Call, Kind::Stream, Kind::Notice];

// The sight line until the config answers.
const DEFAULT_FOCUS_LINE: u16 = 3;

// Blocks kept in the product layer until the config answers.
const DEFAULT_MARGIN: usize = 64;

// Rows a card head or tail may take until the config answers.
const DEFAULT_FOLD: usize = 10;

// Rows one wheel notch walks until the config answers.
const DEFAULT_SCROLL: usize = 10;

// Blocks kept in hand past the screen's edge until the config answers.
const DEFAULT_OVERSCAN: usize = 12;

// The config keys this zone asks for once per attachment.
pub(super) const CONFIG_KEYS: &[&str] = &[
    Lang::KEY,
    "config.ui.tui.zone.main.history.focusLine",
    "config.ui.tui.zone.main.history.cardFoldBudget",
    "config.ui.tui.zone.main.history.cacheMargin",
    "config.ui.tui.zone.main.history.scrollHeight",
    "config.ui.tui.zone.main.history.overscan",
    "config.ui.tui.zone.main.history.todoFold",
    "config.ui.tui.theme.syntax",
];

// The chat history: what the reader sees of the conversation.
pub struct HistoryZone {
    // The one numbered sequence: render order and the content behind it.
    pub(super) seq: Seq,

    // The laid segments around the screen.
    pub(super) run: Run,

    // Where the screen starts.
    pub(super) start: Start,

    // How many blocks may keep their content and product.
    pub(super) margin: usize,

    // Positions whose rows the next draw lays again; `None` = the whole slot, `Some(from)` = its tail.
    pub(super) changed: BTreeMap<i64, Option<usize>>,

    // Blocks the last draw lacked; the next tick asks for their rounds.
    pub(super) missing: Vec<i64>,

    // The checklist's own product.
    pub(super) todo_panel: TodoPanel,
    pub(super) todo: Vec<Task>,
    pub(super) todo_fold: TodoFold,

    // What is still running, in the order it started; only the first one shows.
    pub(super) pin: Vec<Pin>,

    // The phase the spinner reads.
    pub(super) tick: usize,

    // The rows the host granted.
    pub(super) height: u16,
    pub(super) focus_line: usize,
    pub(super) thinking: bool,
    pub(super) tool: bool,
    pub(super) fold: usize,
    pub(super) scroll_height: usize,

    // Blocks kept in hand past the screen's edge in the direction the reader moves.
    pub(super) overscan: usize,
    pub(super) placeholder: String,
    pub(super) cwd: String,

    // The structural window as it last stood.
    pub(super) structure: Structure,

    // The language the banners and the numbers read in.
    pub(super) lang: Lang,

    // The inks code is painted with; titanium until the configured palette answers.
    pub(super) syntax: Syntax,

    // The compaction the server took: its clock, while it runs.
    pub(super) compacting: Option<Instant>,
    // The context as it stood before this compaction.
    pub(super) before: Option<u64>,
    // The context the newest compaction left behind, as the gauge estimates it.
    pub(super) after: Option<u64>,
    // What the outstanding context ask is for.
    pub(super) ask: Option<Ask>,
    // The blocks of a round whose aftermath has not arrived yet.
    pub(super) awaiting: Vec<i64>,

    // The id ranges asked for and not yet answered.
    pub(super) asking: HashSet<[i64; 2]>,

    // A fresh attach lays the structure out again.
    pub(super) needs_layout: bool,

    // A round is running: the statusline's busy glyph is on.
    pub(super) busy: bool,

    // The place the window is waiting to point at, once its content is here.
    pub(super) pending_focus: Option<Target>,

    // The post box, the palette and the draft every zone shares.
    pub(super) shared: Shared,
    pub(super) banner: bool,

    // The conversation this zone follows; `None` = a draft.
    pub(super) session: Option<i64>,

    // What this frame owes the other zones.
    pub(super) shouts: Vec<Shout>,

    // Bumped whenever this zone's rows would differ.
    rev: u64,
}

impl Default for HistoryZone {
    fn default() -> Self {
        HistoryZone {
            seq: Seq::default(),
            run: Run::default(),
            start: Start::Latest,
            margin: DEFAULT_MARGIN,
            changed: BTreeMap::new(),
            missing: Vec::new(),
            todo_panel: TodoPanel::default(),
            todo: Vec::new(),
            todo_fold: TodoFold::default(),
            pin: Vec::new(),
            tick: 0,
            height: 0,
            focus_line: usize::from(DEFAULT_FOCUS_LINE),
            thinking: false,
            tool: false,
            fold: DEFAULT_FOLD,
            scroll_height: DEFAULT_SCROLL,
            overscan: DEFAULT_OVERSCAN,
            placeholder: "thinking…".to_string(),
            cwd: String::new(),
            structure: Structure::default(),
            lang: Lang::default(),
            syntax: Syntax::default(),
            compacting: None,
            before: None,
            after: None,
            ask: None,
            awaiting: Vec::new(),
            asking: HashSet::new(),
            needs_layout: false,
            busy: false,
            pending_focus: None,
            shared: Shared::default(),
            session: None,
            banner: true,
            shouts: Vec::new(),
            rev: 0,
        }
    }
}

impl HistoryZone {
    // Run one operation that needs the sequence, the run, the range and the options at once.
    pub(super) fn with_draw<'a, R>(&'a mut self, f: impl FnOnce(&mut Draw<'a>) -> R) -> R {
        let HistoryZone {
            seq,
            run,
            start,
            thinking,
            tool,
            placeholder,
            cwd,
            fold,
            lang,
            syntax,
            ..
        } = self;
        let opts = Opts {
            thinking: *thinking,
            tool: *tool,
            placeholder: placeholder.as_str(),
            cwd: cwd.as_str(),
            fold: *fold,
            lang: *lang,
            syntax,
        };
        let mut draw = Draw {
            seq,
            run,
            start,
            opts,
            missing: Vec::new(),
        };
        f(&mut draw)
    }

    // The screen: the transcript, the checklist and the running label, in one run.
    pub fn render_rows(&mut self, term_w: u16, accent: Accent) -> Vec<Line<'static>> {
        let width = usize::from(term_w.max(1));
        let height = usize::from(self.height).max(1);
        let pin = self.pin_rows(width);
        let (missing, lines) = self.with_draw(|draw| {
            draw.run.set_pin(pin);
            let lines = draw.render(height, accent);
            (std::mem::take(&mut draw.missing), lines)
        });
        self.missing = missing;
        // A draft draws the wordmark instead of the rows it does not have.
        if self.banner
            && let Some(mark) = banner::screen(width, height)
        {
            return mark;
        }
        lines
    }

    // One round's side effects, before the draw: the changed set settles, and what the last draw lacked leaves as a request.
    pub(in crate::ui::tui::zone::main) fn tick(&mut self) {
        self.settle_dirty();
        let missing = std::mem::take(&mut self.missing);
        self.ask_turns_of(&missing);
    }

    // Positions whose content changed lose their rows once; content past the budget leaves.
    pub(super) fn settle_dirty(&mut self) {
        for (num, grown) in std::mem::take(&mut self.changed) {
            match grown {
                Some(from) => self.run.forget_pieces(num, from),
                None => {
                    self.run.forget(num);
                    self.seq.set_product(num, None);
                }
            }
        }
        // The reader's window: the places the run laid, the place the range starts, and one overscan on either side; without it a fetch is dropped before the draw can lay it.
        let window = {
            let mut span = self.run.reach();
            if let Start::At(id, _) = self.start {
                let num = id.num;
                span = Some(match span {
                    Some((lo, hi)) => (lo.min(num), hi.max(num)),
                    None => (num, num),
                });
            }
            let pad = self.overscan as i64;
            span.map(|(lo, hi)| (lo - pad, hi + pad))
        };
        let HistoryZone {
            seq,
            run,
            margin,
            asking,
            missing,
            ..
        } = self;
        let evicted = seq.evict(*margin, |id, num| {
            run.holds(num)
                || missing.contains(&id)
                || window.is_some_and(|(lo, hi)| (lo..=hi).contains(&num))
                || asking.iter().any(|[lo, hi]| (*lo..=*hi).contains(&id))
        });
        for num in evicted {
            run.forget(num);
        }
    }

    // Every laid row and built product goes: options, width, or the language moved.
    pub(super) fn reflow(&mut self) {
        self.seq.drop_products();
        self.run.clear();
    }

    // One position's text grew in place: the run lays its tail again, the product stays.
    pub(super) fn grow(&mut self, num: i64, from: usize) {
        self.changed
            .entry(num)
            .and_modify(|at| {
                if let Some(old) = at {
                    *old = (*old).min(from);
                }
            })
            .or_insert(Some(from));
    }

    // One position's content changed: its rows and its card's rows are laid again.
    pub(super) fn mark(&mut self, num: i64) {
        self.changed.insert(num, None);
        if let Some(card) = self.seq.card_at(num) {
            self.changed.insert(card, None);
        }
    }

    // A line this front end has to say: content moved, so a lasting line retires first.
    pub fn notice(&mut self, text: String, level: Level, life: Life) {
        self.retire_short();
        if life == Life::Long && self.seq.has_notice(&text) {
            return;
        }
        let num = self.seq.notice(text, level, life);
        self.mark(num);
    }

    // Every short line leaves once new content lands.
    pub(super) fn retire_short(&mut self) {
        let gone = self.seq.kill_short();
        for num in gone {
            self.mark(num);
        }
    }

    // The sequence goes, and the run, the checklist and the range with it.
    pub(in crate::ui::tui::zone::main) fn destroy(&mut self) {
        self.seq.clear();
        self.run.clear();
        self.changed.clear();
        self.missing.clear();
        self.start = Start::Latest;
        self.structure.clear();
        self.asking.clear();
        self.todo.clear();
        self.todo_panel.changed();
        self.pin.clear();
        self.tick = 0;
        self.pending_focus = None;
        self.needs_layout = false;
        self.busy = false;
        self.compacting = None;
        self.before = None;
        self.after = None;
        self.ask = None;
        self.awaiting.clear();
    }

    // One user line this front end or another wrote: it takes its place at the newest end.
    pub(super) fn echo(&mut self, text: &str, prefix: Option<&str>, suffix: Option<&str>) {
        self.retire_short();
        let mut block = Block::line(BlockKind::User, text);
        block.prefix = prefix.map(str::to_string);
        block.suffix = suffix.map(str::to_string);
        let num = self.seq.append_running(block);
        self.mark(num);
        self.shouts
            .push(Shout::new(name::TICK, serde_json::json!({})));
    }

    // The three shared handles arrive once, at boot.
    pub(in crate::ui::tui::zone::main) fn bind(&mut self, shared: Shared) {
        self.shared = shared;
    }

    // One frame out: every ask this zone makes carries the session it reads.
    pub(super) fn ask(&self, name: &str, mut payload: serde_json::Value) {
        let Some(session) = self.session else {
            return;
        };
        payload["session"] = serde_json::json!(session);
        self.shared.mail.send(Frame::new("call", name, payload));
    }

    // One configuration key; it reads no session.
    pub(in crate::ui::tui::zone::main) fn want(&self, key: &str) {
        self.shared.mail.send(Frame::new(
            "call",
            "config",
            serde_json::json!({"key": key}),
        ));
    }
    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }

    // How often the ESC row changes on its own: the starburst turns 30 times a second.
    pub(crate) fn anim(&self) -> Option<Duration> {
        (!self.pin.is_empty()).then(|| Duration::from_millis(1000 / 30))
    }

    pub(in crate::ui::tui::zone::main) fn claims(&self) -> &'static [Claim] {
        keys::CLAIMS
    }

    pub(in crate::ui::tui::zone::main) fn kinds(&self) -> &'static [Kind] {
        KINDS
    }

    pub(in crate::ui::tui::zone::main) fn revision(&self) -> u64 {
        self.rev
    }

    pub(in crate::ui::tui::zone::main) fn deliver_event(&mut self, frame: &Frame, _size: TermSize) {
        wire::read_frame(self, frame);
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn deliver_action(&mut self, action: &Action) -> bool {
        // Keys read the layout: whatever the stream changed is laid before they run.
        self.settle_dirty();
        let handled = match action {
            Action::ScrollUp { shift } | Action::ScrollDown { shift } => {
                let older = matches!(action, Action::ScrollUp { .. });
                if *shift {
                    self.turn_step(older);
                } else {
                    self.scroll(older, self.scroll_height.max(1));
                }
                true
            }
            Action::Paste(_) => false,
            Action::Key(key) => keys::press(self, *key),
        };
        if handled {
            self.ensure_around();
        }
        self.bump();
        handled
    }

    pub(in crate::ui::tui::zone::main) fn attach(&mut self, session: i64, _size: TermSize) {
        self.session = Some(session);
        self.banner = false;
        self.destroy();
        self.needs_layout = true;
        self.start = Start::Latest;
        for key in CONFIG_KEYS {
            self.want(key);
        }
        // A restored session shows the newest compaction's aftermath, if that is still where the gauge stands.
        self.ask = Some(Ask::Attach);
        self.ask("init", serde_json::json!({}));
        self.ask("meta", serde_json::json!({}));
        self.ask("usage", serde_json::json!({}));
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn detach(&mut self) {
        self.session = None;
        self.banner = true;
        self.destroy();
        self.bump();
    }

    pub(in crate::ui::tui::zone::main) fn take_shouts(&mut self) -> Vec<Shout> {
        std::mem::take(&mut self.shouts)
    }

    pub(in crate::ui::tui::zone::main) fn hear(&mut self, event: &str, content: &Value) {
        match event {
            name::COMPACT_START => self.compact_started(),
            name::CWD => {
                if let Some(path) = content.opt_str("path")
                    && self.cwd != path
                {
                    self.cwd.clear();
                    self.cwd.push_str(path);
                    // Cards name directories: the paths they drew are stale now.
                    self.reflow();
                }
            }
            name::ECHO => {
                // The draft is over the moment this front end puts a message out.
                self.banner = false;
                if let Some(text) = content.opt_str("text") {
                    self.echo(text, content.opt_str("prefix"), content.opt_str("suffix"));
                }
            }
            name::RETRACT => {
                if let Some(num) = self.seq.retract() {
                    self.mark(num);
                }
                let reason = content
                    .opt_str("reason")
                    .unwrap_or("the message never opened a round");
                self.notice(reason.to_string(), Level::Warn, Life::Short);
            }
            name::NOTICE => {
                let level = content.opt_str("level").map_or(Level::Info, Level::of);
                self.notice(content.str("text").to_string(), level, Life::Short);
            }
            _ => {}
        }
        self.bump();
    }
}

impl Pane for HistoryZone {
    fn assign(&mut self, term: TermSize, rows: u16) {
        let height_moved = self.height != rows;
        self.height = rows;
        let width_moved = self.run.set_width(usize::from(term.cols.max(1)));
        if width_moved {
            self.seq.drop_products();
        }
        if height_moved || width_moved {
            self.bump();
        }
    }

    fn on_height_changed(&mut self, rows: u16) {
        if self.height != rows {
            self.height = rows;
            self.bump();
        }
    }
}
