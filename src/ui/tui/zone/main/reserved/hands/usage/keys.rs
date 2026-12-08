// The keys the usage panel borrows, and what each one does to it.

use crate::ui::tui::action::{Key, KeyCode, Mods};
use crate::ui::tui::zone::Claim;
use crate::ui::tui::zone::main::desk::Reply;

use super::intake::UsagePanel;

// No modifiers held.
const PLAIN: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: false,
};

// Esc closes, arrows pick a row, Tab flips the face.
pub(super) const PANEL_KEYS: &[Claim] = &[
    Claim::Key(Key {
        code: KeyCode::Esc,
        mods: PLAIN,
    }),
    Claim::Key(Key {
        code: KeyCode::Up,
        mods: PLAIN,
    }),
    Claim::Key(Key {
        code: KeyCode::Down,
        mods: PLAIN,
    }),
    Claim::Key(Key {
        code: KeyCode::Tab,
        mods: PLAIN,
    }),
];

impl UsagePanel {
    // One borrowed key: move, flip the face, or close.
    pub(super) fn react(&mut self, key: &Key) -> Option<Reply> {
        match key.code {
            KeyCode::Esc => self.close(),
            KeyCode::Up => self.step(-1),
            KeyCode::Down => self.step(1),
            KeyCode::Tab => self.brief = !self.brief,
            _ => {}
        }
        None
    }

    // Move the selection, stopping at either end of the main table and the subagents' rows.
    fn step(&mut self, delta: isize) {
        let picks = self.picks();
        if picks == 0 {
            return;
        }
        let next = self.selected as isize + delta;
        self.selected = next.clamp(0, picks as isize - 1) as usize;
    }
}
