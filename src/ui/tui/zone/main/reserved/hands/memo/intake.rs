// Raw memo answers decoded into names and versions, and the panel's own state.

use ratatui::text::Line;
use serde_json::Value;

use super::keys;
use crate::ui::tui::action::Key;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::main::desk::{MemoAsk, MemoScope, Reply};
use crate::ui::tui::zone::main::reserved::hand::{Hand, MAX_ROWS, Report};
use crate::ui::tui::zone::main::val::Val;

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Ask(MemoAsk),
    Copy(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Item {
    pub(super) scope: MemoScope,
    pub(super) name: String,
    pub(super) content: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Version {
    pub(super) ts: Option<String>,
    pub(super) content: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct View {
    pub(super) scope: MemoScope,
    pub(super) name: String,
    pub(super) versions: Vec<Version>,
    pub(super) selected: usize,
}

impl View {
    pub(super) fn new(scope: MemoScope, name: String) -> Self {
        Self {
            scope,
            name,
            versions: Vec::new(),
            selected: 0,
        }
    }

    pub(super) fn current(&self) -> Option<&Version> {
        self.versions.iter().rev().nth(self.selected)
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub(super) enum Face {
    #[default]
    List,
    History {
        view: View,
        loaded: bool,
    },
    Read {
        view: View,
        row: usize,
    },
}

#[derive(Debug, Default)]
pub struct MemoHand {
    pub(super) open: bool,
    pub(super) items: Vec<Item>,
    pub(super) known: bool,
    pub(super) selected: usize,
    pub(super) face: Face,
    pub(super) note: Option<String>,
    pub(super) out: Vec<Out>,
    pub(super) lang: Lang,
}

fn item_of(row: &Value) -> Option<Item> {
    let scope = match row.opt_str("scope")? {
        "current" => MemoScope::Current,
        "global" => MemoScope::Global,
        _ => return None,
    };
    Some(Item {
        scope,
        name: row.opt_str("name")?.to_string(),
        content: row.str("content").to_string(),
    })
}

impl MemoHand {
    pub fn ask(&mut self, ask: &MemoAsk) {
        self.note = None;
        match ask {
            MemoAsk::List => self.face = Face::List,
            MemoAsk::History { scope, name } => {
                self.face = Face::History {
                    view: View::new(*scope, name.clone()),
                    loaded: false,
                };
            }
            MemoAsk::Add { .. } | MemoAsk::Mod { .. } | MemoAsk::Del { .. } => {}
        }
    }

    pub fn read(&mut self, answer: &Value) {
        if let Some(error) = crate::ui::tui::lang::refused(self.lang, answer) {
            self.note = Some(error);
            self.known = true;
            return;
        }
        if let Some(memos) = answer.opt_arr("memos") {
            self.items = memos.iter().filter_map(item_of).collect();
            self.known = true;
            self.selected = self.selected.min(self.items.len().saturating_sub(1));
            return;
        }
        if let Some(rows) = answer.opt_arr("versions")
            && let Face::History { view, loaded } = &mut self.face
        {
            view.versions = rows
                .iter()
                .map(|row| Version {
                    ts: row.opt_str("ts").map(str::to_string),
                    content: row.str("content").to_string(),
                })
                .collect();
            view.selected = 0;
            *loaded = true;
        }
    }

    pub fn wrote(&mut self, answer: &Value) {
        if let Some(error) = crate::ui::tui::lang::refused(self.lang, answer) {
            self.note = Some(error);
            return;
        }
        let scope = answer.str("scope");
        let name = answer.str("name");
        self.note = Some(match (self.lang, answer.u64("removed")) {
            (Lang::En, Some(0)) => format!("no {scope}/{name}"),
            (Lang::En, Some(_)) => format!("removed {scope}/{name}"),
            (Lang::En, None) => format!("written {scope}/{name}"),
            (Lang::Zh, Some(0)) => format!("没有 {scope}/{name}"),
            (Lang::Zh, Some(_)) => format!("已删除 {scope}/{name}"),
            (Lang::Zh, None) => format!("已写入 {scope}/{name}"),
        });
        self.out.push(Out::Ask(MemoAsk::List));
    }

    pub fn drain(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    pub(super) fn current(&self) -> Option<&Item> {
        self.items.get(self.selected)
    }
}

impl Hand for MemoHand {
    fn arrived(&mut self) {
        self.open = true;
    }

    fn report(&self) -> Report {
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
