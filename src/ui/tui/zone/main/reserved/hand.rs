// The temp hand's contract: report on arrival, read its own keys, draw its own rows.

use ratatui::text::Line;

use crate::ui::tui::action::{Key, KeyCode, Mods};
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::Claim;

use super::super::desk::Reply;
use super::pools::Pools;

// What a hand asks for when it takes the desk.
#[derive(Debug, Clone, Copy)]
pub struct Report {
    // Rows it wants, fixed from arrival to departure.
    pub rows: u16,
    // Keys it borrows: while on duty these go to it and to nobody else.
    pub keys: &'static [Claim],
}

pub trait Hand {
    // On arrival, before the first report.
    fn arrived(&mut self);

    // Rows, keys, feeds; read once, then kept until the hand leaves.
    fn report(&self) -> Report;

    // Has what it needs to report? The desk waits for this before freezing the height.
    fn ready(&self) -> bool {
        true
    }

    // Still on duty? `false` = the desk drops it.
    fn stays(&self) -> bool {
        true
    }

    // The workspace a path completes against.
    fn place(&mut self, _cwd: &str) {}

    // The name pools, once the session has answered.
    fn pools(&mut self, _pools: &Pools) {}

    fn text(&mut self, _text: &str, _cursor: usize) {}

    fn col(&mut self, _col: u16) {}

    // One borrowed key; `Some` = something for the editor.
    fn on_key(&mut self, _key: &Key) -> Option<Reply> {
        None
    }

    fn draw(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>>;

    // Leaving: put your own state away.
    fn left(&mut self);
}

// Idle height: one blank row, so the layout never jumps on arrival or departure.
pub const IDLE_ROWS: u16 = 1;

// Rows the desk may hold at once, whatever a hand reports.
pub const MAX_ROWS: u16 = 8;

pub(crate) const fn key(code: KeyCode) -> Claim {
    Claim::Key(Key {
        code,
        mods: Mods {
            ctrl: false,
            alt: false,
            shift: false,
        },
    })
}

pub(crate) const fn shifted(code: KeyCode) -> Claim {
    Claim::Key(Key {
        code,
        mods: Mods {
            ctrl: false,
            alt: false,
            shift: true,
        },
    })
}

pub(crate) const fn alt(code: KeyCode) -> Claim {
    Claim::Key(Key {
        code,
        mods: Mods {
            ctrl: false,
            alt: true,
            shift: false,
        },
    })
}

pub(crate) const fn alt_shifted(code: KeyCode) -> Claim {
    Claim::Key(Key {
        code,
        mods: Mods {
            ctrl: false,
            alt: true,
            shift: true,
        },
    })
}

// Where a scrolling window starts, so the selected row stays inside it.
pub(crate) fn window_start(len: usize, visible: usize, selected: usize) -> usize {
    if len <= visible {
        return 0;
    }
    selected
        .saturating_add(1)
        .saturating_sub(visible)
        .min(len - visible)
}

// Move a selection index by `delta`, clamping to `[0, len - 1]`.
pub(crate) fn step_clamp(cur: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (cur as isize + delta).clamp(0, len as isize - 1) as usize
}

// Move a selection index by `delta`, wrapping around `len`.
pub(crate) fn step_wrap(cur: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (cur as isize + delta).rem_euclid(len as isize) as usize
}
