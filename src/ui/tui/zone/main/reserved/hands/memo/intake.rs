// Raw memo answers decoded into names and versions, and the panel's own state.

use ratatui::text::Line;
use serde_json::Value;

use crate::ui::tui::action::Key;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::main::desk::{MemoAsk, MemoScope, Reply};
use crate::ui::tui::zone::main::reserved::hand::{Hand, MAX_ROWS, Report};

use super::keys;

// What the hand asks the desk to carry out.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Ask(MemoAsk),
    Copy(String),
}

// One row of the name list; `content` is its newest version.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Item {
    pub(super) scope: MemoScope,
    pub(super) name: String,
    pub(super) content: String,
}

// One saved version, newest last.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Version {
    pub(super) ts: Option<String>,
    pub(super) content: String,
}

// The face the panel shows.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Face {
    List,
    History {
        scope: MemoScope,
        name: String,
        versions: Vec<Version>,
        selected: usize,
        loaded: bool,
    },
    Read {
        scope: MemoScope,
        name: String,
        versions: Vec<Version>,
        selected: usize,
        row: usize,
    },
}

// The panel's state.
#[derive(Debug)]
pub struct MemoHand {
    pub(super) open: bool,
    // Every name in both scopes, decoded from `call memo list`.
    pub(super) items: Vec<Item>,
    // The list answered once; before that the panel draws blank.
    pub(super) known: bool,
    // The row the list has selected.
    pub(super) selected: usize,
    pub(super) face: Face,
    pub(super) note: Option<String>,
    pub(super) out: Vec<Out>,
    // The language the notes are said in; `en` until the desk says otherwise.
    pub(super) lang: Lang,
}

impl Default for MemoHand {
    fn default() -> Self {
        Self {
            open: false,
            items: Vec::new(),
            known: false,
            selected: 0,
            face: Face::List,
            note: None,
            out: Vec::new(),
            lang: Lang::default(),
        }
    }
}

// One `call memo list` row, decoded.
fn item_of(row: &Value) -> Option<Item> {
    Some(Item {
        scope: scope_of(row.get("scope")?.as_str()?)?,
        name: row.get("name")?.as_str()?.to_string(),
        content: row
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    })
}

fn scope_of(text: &str) -> Option<MemoScope> {
    match text {
        "current" => Some(MemoScope::Current),
        "global" => Some(MemoScope::Global),
        _ => None,
    }
}

impl MemoHand {
    // A new ask landed. A write leaves the face where it is.
    pub fn ask(&mut self, ask: &MemoAsk) {
        self.note = None;
        match ask {
            MemoAsk::List => self.face = Face::List,
            MemoAsk::History { scope, name } => {
                self.face = Face::History {
                    scope: *scope,
                    name: name.clone(),
                    versions: Vec::new(),
                    selected: 0,
                    loaded: false,
                };
            }
            MemoAsk::Add { .. } | MemoAsk::Mod { .. } | MemoAsk::Del { .. } => {}
        }
    }

    // One `call memo` answer: the list, or one name's versions.
    pub fn read(&mut self, answer: &Value) {
        if let Some(error) = crate::ui::tui::lang::refused(self.lang, answer) {
            self.note = Some(error);
            self.known = true;
            return;
        }
        if let Some(memos) = answer.get("memos").and_then(Value::as_array) {
            self.items = memos.iter().filter_map(item_of).collect();
            self.known = true;
            self.selected = self.selected.min(self.items.len().saturating_sub(1));
            return;
        }
        if let Some(rows) = answer.get("versions").and_then(Value::as_array)
            && let Face::History {
                versions,
                selected,
                loaded,
                ..
            } = &mut self.face
        {
            *versions = rows
                .iter()
                .filter_map(|row| {
                    Some(Version {
                        ts: row.get("ts").and_then(Value::as_str).map(str::to_string),
                        content: row
                            .get("content")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    })
                })
                .collect();
            *selected = 0;
            *loaded = true;
        }
    }

    // One `post memo` answer: the note, and a fresh list.
    pub fn wrote(&mut self, answer: &Value) {
        if let Some(error) = crate::ui::tui::lang::refused(self.lang, answer) {
            self.note = Some(error);
            return;
        }
        let scope = answer
            .get("scope")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let name = answer
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        self.note = Some(
            match (self.lang, answer.get("removed").and_then(Value::as_u64)) {
                (Lang::En, Some(0)) => format!("no {scope}/{name}"),
                (Lang::En, Some(_)) => format!("removed {scope}/{name}"),
                (Lang::En, None) => format!("written {scope}/{name}"),
                (Lang::Zh, Some(0)) => format!("没有 {scope}/{name}"),
                (Lang::Zh, Some(_)) => format!("已删除 {scope}/{name}"),
                (Lang::Zh, None) => format!("已写入 {scope}/{name}"),
            },
        );
        self.out.push(Out::Ask(MemoAsk::List));
    }

    pub fn drain(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    // The language the notes are said in.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    // The list row under the cursor.
    pub(super) fn current(&self) -> Option<&Item> {
        self.items.get(self.selected)
    }
}

impl Hand for MemoHand {
    fn arrived(&mut self) {
        self.open = true;
    }

    fn report(&self) -> Report {
        // Eight rows whatever the face: the strip shows text, so its height never moves.
        Report {
            rows: MAX_ROWS,
            keys: keys::PANEL,
        }
    }

    fn stays(&self) -> bool {
        self.open
    }

    fn on_key(&mut self, key: &Key) -> Option<Reply> {
        self.react(key)
    }

    fn draw(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>> {
        self.render(width, rows, accent)
    }

    fn left(&mut self) {
        self.open = false;
        self.out.clear();
    }
}
