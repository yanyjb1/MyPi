// The block tree: a full-screen navigator over the blocks of one conversation.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use super::source::Row;
use crate::ui::tui::action::{Action, Key, KeyCode, Mods};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::zone::page::{Picker, back, block_summary, list_keys, merge_ranges, read_lang};
use crate::ui::tui::zone::{
    Claim, Frame, Kind, Local, Memo, Outcome, Shared, Structure, TermSize, Val, Zone, ZoneId,
};

// Shift held.
const SHIFT: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: true,
};

// Whether Enter may rewind, or is only allowed to look.
const CHERISH_KEY: &str = "config.ui.tui.zone.tree.cherishYourWords";

// One block, as the tree draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub kind: String,
    pub text: String,
    // The block's own text when it is a user message.
    pub body: Option<String>,
}

impl Node {
    fn of(row: &Value) -> Option<(i64, Node)> {
        let (id, kind, text) = block_summary(row)?;
        let body = (kind == "user")
            .then(|| row.opt_str("content").or_else(|| row.opt_str("text")))
            .flatten()
            .map(str::to_string);
        Some((id, Node { kind, text, body }))
    }
}

#[derive(Default)]
pub struct TreeZone {
    pub(super) shared: Shared,
    pub(super) size: Option<TermSize>,
    session: Option<i64>,
    pub(super) structure: Structure,
    blocks: BTreeMap<i64, Node>,
    pub(super) picker: Picker<Row>,
    pub(super) only_user: bool,
    // Shift+Enter rewinds instead of looking: `config.ui.tui.zone.tree.cherishYourWords`.
    pub(super) cherish: bool,
    // The language the page is written in; `en` until the config answers.
    pub(super) lang: Lang,
    // The cursor has found the newest block once; after that it stays where the reader put it.
    landed: bool,
    // The id ranges asked for and not yet answered.
    asking: HashSet<[i64; 2]>,
    // The rows are stale and must be rebuilt before the next draw.
    stale: bool,
    // Bumped whenever this zone's rows would differ.
    rev: u64,
}

impl TreeZone {
    // Rebuild the rows and the visible set, keeping the selected block where possible.
    fn sync(&mut self) {
        if !self.stale {
            return;
        }
        self.stale = false;
        let lang = self.lang;
        let keep = self.picker.row().map(|row| row.block_id);
        let rows = super::source::rows(&self.structure, &self.blocks, self.only_user);
        self.picker
            .replace(rows, |row| super::render::haystack(row, lang));
        let at = self
            .landed
            .then(|| keep.and_then(|id| self.picker.position(|row| row.block_id == id)))
            .flatten();
        if let Some(index) = at {
            self.picker.select(index);
        } else if !self.landed && self.picker.visible_len() > 0 {
            // The newest block is only known once the blocks themselves are here.
            self.picker.last();
            self.landed = true;
        }
        let last = self.picker.visible_len().saturating_sub(1);
        self.picker.set_scroll(self.picker.scroll().min(last));
    }

    // The rows the body may take, the header and the hints excluded.
    fn body(&self) -> usize {
        let size = self.size.unwrap_or(TermSize { cols: 80, rows: 24 });
        let hints = super::render::hints(self.lang, self.cherish, self.only_user);
        super::render::body_rows(size, &hints)
    }

    // Ask for the blocks the window shows and does not hold yet.
    fn wanted(&mut self) {
        if self.picker.visible_len() == 0 {
            return;
        }
        let body = self.body().max(1);
        self.picker.settle_scroll(body);
        let from = self.picker.scroll().min(self.picker.visible_len());
        let to = (from + body).min(self.picker.visible_len());
        let mut ids: Vec<i64> = (from..to)
            .filter_map(|i| self.picker.row_at(i))
            .map(|row| row.block_id)
            .filter(|id| !self.blocks.contains_key(id))
            .collect();
        ids.sort_unstable();
        ids.dedup();

        let fresh = merge_ranges(&ids, &self.structure, &mut self.asking);
        let Some(session) = self.session else {
            return;
        };
        if fresh.is_empty() {
            return;
        }
        self.shared.mail.send(Frame::new(
            "call",
            "blocks",
            json!({"session": session, "ranges": fresh}),
        ));
    }

    // The block and the round just before this one, oldest round first.
    fn before(&self, id: i64) -> Option<(i64, i64)> {
        let mut previous = None;
        for turn in self.structure.turns().rev() {
            for at in turn.blocks() {
                if at == id {
                    return previous;
                }
                previous = Some((at, turn.id));
            }
        }
        None
    }

    fn merge(&mut self, rows: &Value) {
        for row in rows.as_array().into_iter().flatten() {
            if let Some((id, node)) = Node::of(row) {
                self.blocks.insert(id, node);
            }
        }
        self.stale = true;
    }

    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }

    fn act(&mut self, action: &Action) -> (Outcome, Vec<Local>) {
        self.sync();
        if let Action::Key(key) = action {
            match key.code {
                KeyCode::Tab => {
                    self.only_user = !self.only_user;
                    self.stale = true;
                    self.picker.set_scroll(0);
                    self.sync();
                    self.wanted();
                    return (Outcome::Stay, Vec::new());
                }
                KeyCode::Enter => {
                    if key.mods.shift == self.cherish {
                        let (Some(row), Some(session)) = (self.picker.row(), self.session) else {
                            return (Outcome::Stay, Vec::new());
                        };
                        // The request keeps everything up to the block it names, so the row itself is the cut.
                        let Some((block, turn)) = self.before(row.block_id) else {
                            return (Outcome::Stay, Vec::new());
                        };
                        let mut locals = Vec::new();
                        if let Some(text) = row.body.clone().filter(|text| !text.is_empty()) {
                            locals.push(Local::Copy(text));
                        }
                        self.shared.mail.send(Frame::new(
                            "post",
                            "meta",
                            json!({
                                "name": "rewind",
                                "content": {"session": session, "turn": turn, "block": block},
                            }),
                        ));
                        return (back(), locals);
                    }
                    let memo = self
                        .picker
                        .row()
                        .map(|row| vec![("tree.focus".to_string(), row.block_id.to_string())])
                        .unwrap_or_default();
                    return (
                        Outcome::Show {
                            to: ZoneId::Main,
                            memo,
                        },
                        Vec::new(),
                    );
                }
                KeyCode::Esc => return (back(), Vec::new()),
                _ => {}
            }
        }
        let lang = self.lang;
        let _ = self.picker.handle_nav(action, 10, 10)
            || self
                .picker
                .handle_filter(action, move |row| super::render::haystack(row, lang));
        self.wanted();
        (Outcome::Stay, Vec::new())
    }
}

impl Zone for TreeZone {
    fn bind(&mut self, shared: Shared) {
        self.shared = shared;
    }

    fn keys(&self) -> Vec<Claim> {
        list_keys(
            true,
            &[Claim::Key(Key {
                code: KeyCode::Enter,
                mods: SHIFT,
            })],
        )
    }

    fn kinds(&self) -> &'static [Kind] {
        &[Kind::Call]
    }

    fn start(&mut self, size: TermSize, _memo: &Memo) -> Vec<Local> {
        self.size = Some(size);
        self.stale = true;
        self.landed = false;
        self.asking.clear();
        self.sync();
        if let Some(session) = self.session {
            for letter in [
                Frame::new("call", "init", json!({"session": session})),
                Frame::new("call", "config", json!({"key": CHERISH_KEY})),
                Frame::new("call", "config", json!({"key": Lang::KEY})),
            ] {
                self.shared.mail.send(letter);
            }
        }
        self.bump();
        Vec::new()
    }

    fn session(&mut self, id: Option<i64>) -> Vec<Local> {
        self.session = id;
        if id.is_none() {
            self.structure.clear();
            self.blocks.clear();
            self.picker.clear();
            self.only_user = false;
            self.stale = true;
        }
        self.bump();
        Vec::new()
    }

    fn tick(&mut self) -> Vec<Local> {
        let before = (self.picker.selected(), self.picker.scroll());
        self.sync();
        self.picker.settle_scroll(self.body());
        if (self.picker.selected(), self.picker.scroll()) != before {
            self.bump();
        }
        Vec::new()
    }

    fn revision(&self) -> u64 {
        self.rev
    }

    fn event(&mut self, frame: &Frame) -> Vec<Local> {
        match (frame.kind.as_str(), frame.name.as_str()) {
            ("call", "init") => {
                if let Some(snapshot) = frame.payload.get("structure") {
                    self.structure = Structure::of(snapshot);
                    self.asking.clear();
                    // The snapshot is authoritative: a block it no longer names cannot come back.
                    let structure = &self.structure;
                    self.blocks.retain(|id, _| structure.owns(*id));
                    self.stale = true;
                }
                if let Some(rows) = frame.payload.get("blocks") {
                    self.merge(rows);
                }
                self.sync();
                self.wanted();
            }
            ("call", "blocks") => {
                if let Some(rows) = frame.payload.get("blocks") {
                    self.merge(rows);
                }
                self.sync();
                self.wanted();
            }
            ("call", "config") => {
                if !read_lang(frame, &mut self.lang)
                    && frame.payload.opt_str("key") == Some(CHERISH_KEY)
                {
                    self.cherish = frame.payload.bool("value");
                }
            }
            ("local", "resized") => {
                if let Some(size) = TermSize::of(&frame.payload) {
                    self.size = Some(size);
                }
            }
            _ => {}
        }
        self.bump();
        Vec::new()
    }

    fn action(&mut self, action: &Action) -> (Outcome, Vec<Local>) {
        let out = self.act(action);
        self.bump();
        out
    }

    fn render(&mut self) -> Vec<ratatui::text::Line<'static>> {
        super::render::lines(self)
    }
}
