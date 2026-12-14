// The keys the transcript consumes, and what each one does to the layout.

use super::prefetch::Start;
use super::zone::HistoryZone;
use crate::ui::tui::action::{Key, KeyCode, Mods};
use crate::ui::tui::zone::Claim;

const NONE: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: false,
};
const CTRL: Mods = Mods {
    ctrl: true,
    alt: false,
    shift: false,
};
const CTRL_SHIFT: Mods = Mods {
    ctrl: true,
    alt: false,
    shift: true,
};

const fn key(code: KeyCode, mods: Mods) -> Claim {
    Claim::Key(Key { code, mods })
}

// The keys history consumes. The input zone yields Ctrl+arrows to it.
pub const CLAIMS: &[Claim] = &[
    key(KeyCode::Char('t'), CTRL),
    key(KeyCode::Char('o'), CTRL),
    key(KeyCode::Up, CTRL),
    key(KeyCode::Down, CTRL),
    key(KeyCode::PageUp, NONE),
    key(KeyCode::PageDown, NONE),
    key(KeyCode::Home, CTRL_SHIFT),
    key(KeyCode::End, CTRL_SHIFT),
    key(KeyCode::PageUp, CTRL),
    key(KeyCode::PageDown, CTRL),
    Claim::Wheel,
    Claim::WheelShift,
];

// One claimed key: `true` when the transcript used it.
pub(super) fn press(zone: &mut HistoryZone, key: Key) -> bool {
    match (key.code, key.mods.ctrl, key.mods.shift) {
        (KeyCode::Char('t'), true, _) => {
            zone.thinking = !zone.thinking;
            zone.reflow();
        }
        (KeyCode::Char('o'), true, _) => {
            zone.tool = !zone.tool;
            zone.reflow();
        }
        (KeyCode::Up, true, _) => zone.step_slot(true),
        (KeyCode::Down, true, _) => zone.step_slot(false),
        (KeyCode::PageUp, true, _) => zone.first(),
        (KeyCode::PageDown, true, _) => zone.start = Start::Latest,
        (KeyCode::PageUp, false, _) => zone.scroll(true, usize::from(zone.height)),
        (KeyCode::PageDown, false, _) => zone.scroll(false, usize::from(zone.height)),
        (KeyCode::Home, true, true) => zone.align(false),
        (KeyCode::End, true, true) => zone.align(true),
        _ => return false,
    }
    true
}
