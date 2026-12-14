// Key to intent: the input zone's own reading of a key press, one key to one meaning.

use crate::ui::tui::action::{Key, KeyCode, Mods};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    Insert(char),
    Paste(String),
    Newline,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    LineHome,
    LineEnd,
    DocHome,
    DocEnd,
    WordLeft,
    WordRight,
    DeleteWordBackward,
    DeleteWordForward,
    DeleteToLineStart,
    DeleteToLineEnd,
    Undo,
    Redo,
    ClearInput,
    Submit,
    TakeBack,
    Esc,
    #[cfg(feature = "figures_in_tui")]
    OpenFigures,
    CycleEffort,
    None,
}

pub fn translate(key: Key) -> Intent {
    let Key {
        code,
        mods: Mods { ctrl, alt, shift },
    } = key;
    match (code, ctrl, alt, shift) {
        (KeyCode::Char('c'), true, _, _) => Intent::ClearInput,
        (KeyCode::Char('z'), true, _, true) => Intent::Redo,
        (KeyCode::Char('z'), true, _, false) => Intent::Undo,
        (KeyCode::Tab, _, _, true) => Intent::CycleEffort,
        #[cfg(feature = "figures_in_tui")]
        (KeyCode::Char('g'), true, _, _) => Intent::OpenFigures,
        (KeyCode::Esc, false, false, _) => Intent::Esc,
        (KeyCode::Enter, _, true, _) | (KeyCode::Enter, _, _, true) => Intent::Newline,
        (KeyCode::Enter, _, false, false) => Intent::Submit,
        (KeyCode::Char('j'), true, _, _) => Intent::Newline,
        (KeyCode::Backspace, true, _, _) | (KeyCode::Backspace, _, true, _) => {
            Intent::DeleteWordBackward
        }
        (KeyCode::Backspace, false, false, _) => Intent::Backspace,
        (KeyCode::Delete, true, _, _) | (KeyCode::Delete, _, true, _) => Intent::DeleteWordForward,
        (KeyCode::Delete, false, false, _) => Intent::Delete,
        (KeyCode::Char('d'), true, _, _) => Intent::Delete,
        (KeyCode::Char('w' | 'h'), true, _, _) => Intent::DeleteWordBackward,
        (KeyCode::Char('d'), false, true, _) => Intent::DeleteWordForward,
        (KeyCode::Char('u'), true, _, _) => Intent::DeleteToLineStart,
        (KeyCode::Char('k'), true, _, _) => Intent::DeleteToLineEnd,
        (KeyCode::Left, true, _, _) => Intent::WordLeft,
        (KeyCode::Left, false, _, _) => Intent::Left,
        (KeyCode::Right, true, _, _) => Intent::WordRight,
        (KeyCode::Right, false, _, _) => Intent::Right,
        (KeyCode::Up, _, true, _) => Intent::TakeBack,
        (KeyCode::Up, false, false, _) => Intent::Up,
        (KeyCode::Down, false, _, _) => Intent::Down,
        (KeyCode::Home, true, _, _) => Intent::DocHome,
        (KeyCode::Home, false, _, _) => Intent::LineHome,
        (KeyCode::End, true, _, _) => Intent::DocEnd,
        (KeyCode::End, false, _, _) => Intent::LineEnd,
        (KeyCode::Char('v'), true, _, _) => Intent::Paste(String::new()),
        (KeyCode::Char(c), false, _, _) => Intent::Insert(c),
        _ => Intent::None,
    }
}
