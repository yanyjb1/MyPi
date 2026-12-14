// Statusline colors: one snapshot per frame, built from the live accent.

use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::ui::tui::theme::{Accent, fixed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Accent,
    Gold,
    Muted,
    Capsule,
    Text,
    GitClean,
    GitDirty,
    Sep,
}

#[derive(Debug, Clone, Copy)]
pub struct StatusTheme {
    accent: Color,
}

impl StatusTheme {
    pub fn new(accent: Accent) -> Self {
        Self {
            accent: accent.color(),
        }
    }

    pub fn get(&self, tok: Slot) -> Color {
        match tok {
            Slot::Accent => self.accent,
            Slot::Gold => fixed::STATUS_COST,
            Slot::Muted => fixed::MUTED,
            Slot::Capsule => fixed::USER_BG,
            Slot::Text => fixed::STATUS_PATH,
            Slot::GitClean => fixed::STATUS_GIT_CLEAN,
            Slot::GitDirty => fixed::STATUS_GIT_DIRTY,
            Slot::Sep => fixed::STATUS_SEP,
        }
    }

    pub fn capsule(&self, text: impl Into<String>, fg: Color) -> Span<'static> {
        Span::styled(text.into(), Style::new().bg(self.get(Slot::Capsule)).fg(fg))
    }

    pub fn on_capsule(&self, text: impl Into<String>) -> Span<'static> {
        Span::styled(text.into(), Style::new().bg(self.get(Slot::Capsule)))
    }

    pub fn sep(&self, text: impl Into<String>) -> Span<'static> {
        self.capsule(text, self.get(Slot::Sep))
    }

    pub fn fg(&self, text: impl Into<String>, tok: Slot) -> Span<'static> {
        Span::styled(text.into(), Style::new().fg(self.get(tok)))
    }

    pub fn plain(&self, text: impl Into<String>) -> Span<'static> {
        Span::styled(text.into(), Style::new())
    }
}
