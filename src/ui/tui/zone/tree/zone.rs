// The block tree: a full-screen navigator over all branches of one conversation tree.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use super::source::{Branch, Row};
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

// Ctrl held.
const CTRL: Mods = Mods {
    ctrl: true,
    alt: false,
    shift: false,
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
    // Pairing key shared by a tool request and its result.
    pub call_id: Option<String>,
    // Tool name on a tool request block.
    pub tool_name: Option<String>,
    // One-line intent written by the model on a tool request block.
    pub intent: Option<String>,
    // Aggregated outcome on a tool result block: Some(true) = ok, Some(false) = error.
    pub ok: Option<bool>,
}

impl Node {
    fn of(row: &Value) -> Option<(i64, Node)> {
        let (id, kind, text) = block_summary(row)?;
        let body = (kind == "user")
            .then(|| row.opt_str("content").or_else(|| row.opt_str("text")))
            .flatten()
            .map(str::to_string);
        let call_id = row.opt_str("call_id").map(str::to_string);
        let tool_name = (kind == "tool_call")
            .then(|| row.opt_str("name"))
            .flatten()
            .map(str::to_string);
        let intent = (kind == "tool_call")
            .then(|| row.opt_str("intent"))
            .flatten()
            .map(|s| s.lines().next().unwrap_or("").trim().to_string())
            .filter(|s| !s.is_empty());
        let ok = (kind == "tool_result")
            .then(|| {
                row.get("ok")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().all(|item| item.bool("ok")))
            })
            .flatten();
        Some((
            id,
            Node {
                kind,
                text,
                body,
                call_id,
                tool_name,
                intent,
                ok,
            },
        ))
    }
}

#[derive(Default)]
pub struct TreeZone {
    pub(super) shared: Shared,
    pub(super) size: Option<TermSize>,
    session: Option<i64>,
    pub(super) structure: Structure,
    branches: Vec<Branch>,
    blocks: BTreeMap<i64, Node>,
    pub(super) picker: Picker<Row>,
    pub(super) only_user: bool,
    // User message block ids expanded inline via Ctrl+O.
    pub(super) expanded: HashSet<i64>,
    // Shift+Enter rewinds instead of looking: `config.ui.tui.zone.tree.cherishYourWords`.
    pub(super) cherish: bool,
    // The language the page is written in; `en` until the config answers.
    pub(super) lang: Lang,
    // The cursor has found the newest block once; after that it stays where the reader put it.
    landed: bool,
    // Per-session id ranges asked for and not yet answered.
    asking: BTreeMap<i64, HashSet<[i64; 2]>>,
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
        let keep = self
            .picker
            .row()
            .map(|row| (row.block_id, row.session_id, row.turn_id));
        let rows = super::source::rows(&self.branches, self.session, &self.blocks, self.only_user);
        self.picker
            .replace(rows, |row| super::render::haystack(row, lang));
        let at = self
            .landed
            .then(|| {
                keep.and_then(|(id, sid, tid)| {
                    self.picker
                        .position(|row| row.block_id == id)
                        .or_else(|| {
                            self.picker
                                .position(|row| row.session_id == sid && row.turn_id == tid)
                        })
                        .or_else(|| self.picker.position(|row| row.turn_id == tid))
                })
            })
            .flatten();
        if let Some(index) = at {
            self.picker.select(index);
        } else if !self.landed && self.picker.visible_len() > 0 {
            let current_tail = (0..self.picker.visible_len())
                .rev()
                .find(|&i| self.picker.row_at(i).is_some_and(|r| r.current));
            if let Some(idx) = current_tail {
                self.picker.select(idx);
            } else {
                self.picker.last();
            }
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

    // Ask for the blocks the window shows and does not hold yet, grouped by branch session id.
    fn wanted(&mut self) {
        if self.picker.visible_len() == 0 {
            return;
        }
        let body = self.body().max(1);
        super::render::settle_scroll(self, body);
        let from = self.picker.scroll().min(self.picker.visible_len());
        let to = (from + body).min(self.picker.visible_len());
        let mut by_session: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        for i in from..to {
            if let Some(row) = self.picker.row_at(i)
                && !self.blocks.contains_key(&row.block_id)
            {
                by_session.entry(row.session_id).or_default().push(row.block_id);
            }
        }
        for (sid, mut ids) in by_session {
            ids.sort_unstable();
            ids.dedup();
            let Some(branch) = self.branches.iter().find(|b| b.id == sid) else {
                continue;
            };
            let asking = self.asking.entry(sid).or_default();
            let fresh = merge_ranges(&ids, &branch.structure, asking);
            if fresh.is_empty() {
                continue;
            }
            self.shared.mail.send(Frame::new(
                "call",
                "blocks",
                json!({"session": sid, "ranges": fresh}),
            ));
        }
    }

    fn load_branches(&mut self, payload: &Value) {
        let mut parsed = Vec::new();
        if let Some(items) = payload.get("branches").and_then(Value::as_array) {
            for item in items {
                let Some(id) = item.i64("id") else {
                    continue;
                };
                let parent = item.i64("parent");
                let structure = item
                    .get("structure")
                    .map(Structure::of)
                    .unwrap_or_default();
                parsed.push(Branch {
                    id,
                    parent,
                    structure,
                });
            }
        }
        if parsed.is_empty()
            && let Some(sid) = self.session
        {
            parsed.push(Branch {
                id: sid,
                parent: None,
                structure: self.structure.clone(),
            });
        }
        self.branches = parsed;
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
                    self.sync();
                    self.wanted();
                    return (Outcome::Stay, Vec::new());
                }
                KeyCode::Char('o') if key.mods.ctrl => {
                    if let Some(row) = self.picker.row()
                        && row.kind == "user"
                        && row.body.as_deref().is_some_and(|b| !b.is_empty())
                    {
                        let id = row.block_id;
                        if !self.expanded.remove(&id) {
                            self.expanded.insert(id);
                        }
                    }
                    return (Outcome::Stay, Vec::new());
                }
                KeyCode::Enter => {
                    if key.mods.shift == self.cherish {
                        let Some(row) = self.picker.row().cloned() else {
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
                                "content": {
                                    "session": row.session_id,
                                    "turn": row.turn_id,
                                    "block": row.block_id,
                                },
                            }),
                        ));
                        return (back(), locals);
                    }
                    let memo = self
                        .picker
                        .row()
                        .map(|row| {
                            vec![
                                ("tree.focus".to_string(), row.block_id.to_string()),
                                ("tree.session".to_string(), row.session_id.to_string()),
                            ]
                        })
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
            &[
                Claim::Key(Key {
                    code: KeyCode::Enter,
                    mods: SHIFT,
                }),
                Claim::Key(Key {
                    code: KeyCode::Char('o'),
                    mods: CTRL,
                }),
            ],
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
            self.branches.clear();
            self.blocks.clear();
            self.picker.clear();
            self.only_user = false;
            self.expanded.clear();
            self.stale = true;
        }
        self.bump();
        Vec::new()
    }

    fn tick(&mut self) -> Vec<Local> {
        let before = (self.picker.selected(), self.picker.scroll());
        self.sync();
        let body = self.body();
        super::render::settle_scroll(self, body);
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
                    self.load_branches(&frame.payload);
                    self.asking.clear();
                    let branches = &self.branches;
                    self.blocks
                        .retain(|id, _| branches.iter().any(|b| b.structure.owns(*id)));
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
