// The keys the memo panel borrows, and the moves and effects each one drives.

use crate::ui::tui::action::{Key, KeyCode, Mods};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::zone::Claim;
use crate::ui::tui::zone::main::desk::{MemoAsk, Reply};

use super::intake::{Face, MemoHand, Out};

// No modifiers held.
const PLAIN: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: false,
};

const fn key(code: KeyCode) -> Claim {
    Claim::Key(Key { code, mods: PLAIN })
}

const fn shifted(code: KeyCode) -> Claim {
    Claim::Key(Key {
        code,
        mods: Mods {
            ctrl: false,
            alt: false,
            shift: true,
        },
    })
}

// Keys the panel borrows while it is on duty: arrows, vim, wasd, Enter, Shift+Enter, Esc.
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
    // One borrowed key. Enter and its shift matter; everything else is a move or a leave.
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
                } else if matches!(self.face, Face::List) {
                    self.delete();
                } else if matches!(self.face, Face::History { .. }) {
                    self.copy_version();
                } else {
                    self.copy_line();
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

    // Move the selection of whichever face is showing, wrapping around.
    fn step(&mut self, delta: isize) {
        match &mut self.face {
            Face::List => {
                if self.items.is_empty() {
                    return;
                }
                let len = self.items.len() as isize;
                self.selected = ((self.selected as isize + delta).rem_euclid(len)) as usize;
            }
            Face::History {
                versions, selected, ..
            } => {
                if versions.is_empty() {
                    return;
                }
                let len = versions.len() as isize;
                *selected = ((*selected as isize + delta).rem_euclid(len)) as usize;
            }
            Face::Read {
                versions,
                selected,
                row,
                ..
            } => {
                let Some(version) = versions.iter().rev().nth(*selected) else {
                    return;
                };
                let len = version.content.lines().count();
                if len == 0 {
                    return;
                }
                *row = (*row as isize + delta).clamp(0, len as isize - 1) as usize;
            }
        }
    }

    // Open the selected name's versions, or the selected version in full.
    fn enter(&mut self) {
        match self.face.clone() {
            Face::List => {
                let Some(item) = self.current() else {
                    return;
                };
                let (scope, name) = (item.scope, item.name.clone());
                self.face = Face::History {
                    scope,
                    name: name.clone(),
                    versions: Vec::new(),
                    selected: 0,
                    loaded: false,
                };
                self.out.push(Out::Ask(MemoAsk::History { scope, name }));
            }
            Face::History {
                scope,
                name,
                versions,
                selected,
                ..
            } => {
                self.face = Face::Read {
                    scope,
                    name,
                    versions,
                    selected,
                    row: 0,
                };
            }
            Face::Read { .. } => {}
        }
    }

    // Back one face: the version list, or the list of names.
    fn back(&mut self) {
        match self.face.clone() {
            Face::Read {
                scope,
                name,
                versions,
                selected,
                ..
            } => {
                self.face = Face::History {
                    scope,
                    name,
                    versions,
                    selected,
                    loaded: true,
                };
            }
            Face::History { .. } => self.face = Face::List,
            Face::List => {}
        }
    }

    // The selected version goes to the clipboard, whole.
    fn copy_version(&mut self) {
        let Face::History {
            scope,
            name,
            versions,
            selected,
            ..
        } = &self.face
        else {
            return;
        };
        let Some(text) = versions
            .iter()
            .rev()
            .nth(*selected)
            .map(|version| version.content.clone())
        else {
            return;
        };
        let note = match self.lang {
            Lang::En => format!(
                "copied {}/{} version {}",
                scope.as_str(),
                name,
                *selected + 1
            ),
            Lang::Zh => format!("已复制 {}/{} 第 {} 版", scope.as_str(), name, *selected + 1),
        };
        self.note = Some(note);
        self.out.push(Out::Copy(text));
    }

    // The selected line goes to the clipboard, on its own.
    fn copy_line(&mut self) {
        let Face::Read {
            versions,
            selected,
            row,
            ..
        } = &self.face
        else {
            return;
        };
        let Some(line) = versions
            .iter()
            .rev()
            .nth(*selected)
            .and_then(|version| version.content.lines().nth(*row))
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

    // The selected name goes, every version with it.
    fn delete(&mut self) {
        if !matches!(self.face, Face::List) {
            return;
        }
        let Some(item) = self.current().cloned() else {
            return;
        };
        self.out.push(Out::Ask(MemoAsk::Del {
            scope: item.scope,
            name: item.name,
        }));
    }
}
