// The page's words: the head, the position under it, the one line the body says when there is no picture to paint, and the keys.

use ratatui::text::Line;
use serde_json::json;

use super::fetch::State;
use super::zone::FiguresZone;
use crate::ui::tui::theme::fixed;
use crate::ui::tui::zone::TermSize;
use crate::ui::tui::zone::page::{Panel, fg, hints, text};

// The whole page: its head, the position of the picture on show, and the words that stand in when nothing can be painted.
pub(super) fn lines(z: &mut FiguresZone) -> Panel {
    let lang = z.lang;
    let count = z.pictures.len();
    let title = text(lang, "figures_title", json!({"count": count}));

    let note = z.pictures.get(z.at).map(|picture| {
        let position = text(
            lang,
            "figures_position",
            json!({"at": z.at + 1, "count": count}),
        );
        if picture.caption.is_empty() {
            position
        } else {
            format!("{position}  {}", picture.caption)
        }
    });

    let extra = z
        .pictures
        .get(z.at)
        .map(|picture| vec![Line::from(fg(picture.url.clone(), fixed::DIM))])
        .unwrap_or_default();

    Panel {
        size: z.size.unwrap_or(TermSize { cols: 80, rows: 24 }),
        title,
        filter: None,
        note,
        extra,
        empty: stand_in(z),
        hints: hints(
            lang,
            &[
                ("←/→", "hint_prev_next"),
                ("Home/End", "hint_ends"),
                ("Esc", "hint_back"),
                ("q", "hint_quit"),
            ],
        ),
        accent: z.shared.palette.get(),
    }
}

// What the body says when no picture stands in it.
fn stand_in(z: &mut FiguresZone) -> Option<Line<'static>> {
    let lang = z.lang;
    if z.pictures.is_empty() {
        return Some(Line::from(fg(
            text(lang, "figures_empty", json!({})),
            fixed::MUTED,
        )));
    }
    let url = z.pictures.get(z.at)?.url.clone();
    match z.fetch.state(&url) {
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
