// Completion: candidates as a tree, one level asked at a time; engine picks the level, controller holds the popup and the hand, popup draws it.

pub(in crate::ui::tui::zone::main::reserved) mod candidate;
pub(in crate::ui::tui::zone::main::reserved) mod controller;
pub(in crate::ui::tui::zone::main::reserved) mod engine;
pub(in crate::ui::tui::zone::main::reserved) mod popup;

pub(in crate::ui::tui::zone::main::reserved) use controller::CompletionService;
