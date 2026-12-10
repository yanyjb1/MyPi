// The page's words: the head, the position under it, the one line the body says when there is no picture to paint, and the keys.

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use serde_json::json;

use super::fetch::State;
use super::zone::FiguresZone;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::fixed;
use crate::ui::tui::zone::page::{Hint, Panel};

// One sentence of this language, its `{name}` holes filled.
fn text(lang: Lang, key: &str, args: serde_json::Value) -> String {
    crate::i18n::render(lang.code(), key, &args)
}

// A span in one fixed color.
fn fg(text: impl Into<String>, color: ratatui::style::Color) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(color))
}

// The whole page: its head, the position of the picture on show, and the words that stand in when nothing can be painted.
pub(super) fn lines(z: &mut FiguresZone) -> Panel {
    let lang = z.lang();
    let count = z.count();
    let title = text(lang, "figures_title", json!({"count": count}));

    let note = z.shown().map(|picture| {
        let position = text(
            lang,
            "figures_position",
            json!({"at": z.at() + 1, "count": count}),
        );
        match &picture.caption {
            caption if caption.is_empty() => position,
            caption => format!("{position}  {caption}"),
        }
    });

    let empty = stand_in(z);
    let mut extra = Vec::new();
    if let Some(line) = detail(z) {
        extra.push(Line::from(fg(line, fixed::DIM)));
    }

    Panel {
        size: z.term(),
        title,
        filter: None,
        note,
        extra,
        empty,
        hints: hints(lang),
        accent: z.accent(),
    }
}

// What the body says when no picture stands in it.
fn stand_in(z: &mut FiguresZone) -> Option<Line<'static>> {
    let lang = z.lang();
    if z.count() == 0 {
        return Some(Line::from(fg(
            text(lang, "figures_empty", json!({})),
            fixed::MUTED,
        )));
    }
    let url = z.shown()?.url.clone();
    match z.state(&url) {
        State::Ready => None,
        State::Loading => Some(Line::from(fg(
            text(lang, "figures_loading", json!({})),
            fixed::MUTED,
        ))),
        State::Failed(why) => Some(Line::from(fg(
            text(lang, "figures_failed", json!({"detail": why})),
            fixed::ERR,
        ))),
    }
}

// The picture's own address, one line under the body, so a reader can see where it came from.
fn detail(z: &mut FiguresZone) -> Option<String> {
    Some(z.shown()?.url.clone())
}

// Every key the page answers to; a narrow frame keeps the front.
fn hints(lang: Lang) -> Vec<Hint> {
    let hint = |keys: &'static str, key: &str| Hint::new(keys, text(lang, key, json!({})));
    vec![
        hint("←/→", "hint_prev_next"),
        hint("Home/End", "hint_ends"),
        hint("Esc", "hint_back"),
        hint("q", "hint_quit"),
    ]
}
