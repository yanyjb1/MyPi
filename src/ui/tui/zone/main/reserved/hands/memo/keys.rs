// The keys the memo panel borrows, and the moves and effects each one drives.

use super::intake::{Face, MemoHand, Out, View};
use crate::ui::tui::action::{Key, KeyCode};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::zone::Claim;
use crate::ui::tui::zone::main::desk::{MemoAsk, Reply};
use crate::ui::tui::zone::main::reserved::hand::{key, shifted, step_clamp, step_wrap};

pub(super) const PANEL: &[Claim] = &[
    key(KeyCode::Esc),
    key(KeyCode::Up),
    key(KeyCode::Down),
    key(KeyCode::Left),
    key(KeyCode::Right),
    key(KeyCode::Enter),
    shifted(KeyCode::Enter),
    key(KeyCode::Char('k')),
    key(KeyCode::Char('j')),
    key(KeyCode::Char('w')),
    key(KeyCode::Char('s')),
    key(KeyCode::Char('h')),
    key(KeyCode::Char('l')),
    key(KeyCode::Char('a')),
    key(KeyCode::Char('d')),
];

impl MemoHand {
    pub(super) fn react(&mut self, key: &Key) -> Option<Reply> {
        match key.code {
            KeyCode::Esc => {
                if matches!(self.face, Face::List) {
                    self.open = false;
                } else {
                    self.back();
                }
            }
            KeyCode::Enter => {
                if !key.mods.shift {
                    self.enter();
                } else {
                    self.shift_enter();
                }
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('w') => self.step(-1),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('s') => self.step(1),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => self.enter(),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => self.back(),
            _ => {}
        }
        None
    }

    fn step(&mut self, delta: isize) {
        match &mut self.face {
            Face::List => self.selected = step_wrap(self.selected, delta, self.items.len()),
            Face::History { view, .. } => {
                view.selected = step_wrap(view.selected, delta, view.versions.len());
            }
            Face::Read { view, row } => {
                let Some(version) = view.current() else {
                    return;
                };
                *row = step_clamp(*row, delta, version.content.lines().count());
            }
        }
    }

    fn enter(&mut self) {
        match std::mem::take(&mut self.face) {
            Face::List => {
                let Some(item) = self.current() else {
                    return;
                };
                let (scope, name) = (item.scope, item.name.clone());
                self.face = Face::History {
                    view: View::new(scope, name.clone()),
                    loaded: false,
                };
                self.out.push(Out::Ask(MemoAsk::History { scope, name }));
            }
            Face::History { view, .. } => self.face = Face::Read { view, row: 0 },
            read => self.face = read,
        }
    }

    fn back(&mut self) {
        self.face = match std::mem::take(&mut self.face) {
            Face::Read { view, .. } => Face::History { view, loaded: true },
            Face::History { .. } | Face::List => Face::List,
        };
    }

    fn shift_enter(&mut self) {
        match &self.face {
            Face::List => {
                let Some(item) = self.current().cloned() else {
                    return;
                };
                self.out.push(Out::Ask(MemoAsk::Del {
                    scope: item.scope,
                    name: item.name,
                }));
            }
            Face::History { view, .. } => {
                let Some(text) = view.current().map(|v| v.content.clone()) else {
                    return;
                };
                let note = match self.lang {
                    Lang::En => format!(
                        "copied {}/{} version {}",
                        view.scope.as_str(),
                        view.name,
                        view.selected + 1
                    ),
                    Lang::Zh => format!(
                        "已复制 {}/{} 第 {} 版",
                        view.scope.as_str(),
                        view.name,
                        view.selected + 1
                    ),
                };
                self.note = Some(note);
                self.out.push(Out::Copy(text));
            }
            Face::Read { view, row } => {
                let Some(line) = view
                    .current()
                    .and_then(|v| v.content.lines().nth(*row))
                    .map(str::to_string)
                else {
                    return;
                };
                let note = match self.lang {
                    Lang::En => format!("copied line {}", *row + 1),
                    Lang::Zh => format!("已复制第 {} 行", *row + 1),
                };
                self.note = Some(note);
                self.out.push(Out::Copy(line));
            }
        }
    }
}
