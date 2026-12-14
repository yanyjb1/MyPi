// The keys the editor acts on, named one by one.

use crate::ui::tui::action::{Key, KeyCode, Mods};
use crate::ui::tui::zone::Claim;

const fn k(code: KeyCode, ctrl: bool, alt: bool, shift: bool) -> Claim {
    Claim::Key(Key {
        code,
        mods: Mods { ctrl, alt, shift },
    })
}

const fn plain(code: KeyCode) -> Claim {
    k(code, false, false, false)
}

const fn ctrl(code: KeyCode) -> Claim {
    k(code, true, false, false)
}

const fn alt(code: KeyCode) -> Claim {
    k(code, false, true, false)
}

const fn shift(code: KeyCode) -> Claim {
    k(code, false, false, true)
}

pub const CLAIMS: &[Claim] = &[
    Claim::AnyChar,
    Claim::Paste,
    plain(KeyCode::Enter),
    alt(KeyCode::Enter),
    shift(KeyCode::Enter),
    plain(KeyCode::Esc),
    alt(KeyCode::Up),
    plain(KeyCode::Tab),
    plain(KeyCode::Backspace),
    ctrl(KeyCode::Backspace),
    alt(KeyCode::Backspace),
    plain(KeyCode::Delete),
    plain(KeyCode::Left),
    plain(KeyCode::Right),
    plain(KeyCode::Up),
    plain(KeyCode::Down),
    plain(KeyCode::Home),
    plain(KeyCode::End),
    ctrl(KeyCode::Left),
    ctrl(KeyCode::Right),
    ctrl(KeyCode::Home),
    ctrl(KeyCode::End),
    shift(KeyCode::Tab),
    #[cfg(feature = "figures_in_tui")]
    ctrl(KeyCode::Char('g')),
];
