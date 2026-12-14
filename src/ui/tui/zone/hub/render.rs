// The hub page: the child list on top, the chosen child's newest blocks under it.

use ratatui::text::{Line, Span};
use serde_json::json;

use super::zone::{Block, HubZone, Row, title};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::text::{bytes as byte_size, short};
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::page::{
    Hint, Panel, bold, divider, fg, hints as make_hints, role_color, role_label, split_role, text,
};

// Rows one child takes: its title, its figures, the blank under them.
const CHILD: usize = 3;
// The narrowest preview worth drawing at all.
const FLOOR: usize = 3;
// The seam between the list and the preview: a blank, a rule, a blank.
const SEAM: usize = 3;

pub(super) fn lines(z: &mut HubZone) -> Vec<Line<'static>> {
    let Some(size) = z.size else {
        return Vec::new();
    };
    let lang = z.lang;
    let accent = z.shared.palette.get();
    let title_text = text(
        lang,
        "hub_title",
        json!({"count": z.picker.visible_len(), "running": z.running()}),
    );

    let panel = Panel {
        size,
        title: title_text,
        // A handful of children need no filter word; the rows it would take go to the preview.
        filter: None,
        note: Some(text(lang, "hub_note", json!({}))),
        extra: Vec::new(),
        empty: empty(z, lang),
        hints: hints(lang, z.peek),
        accent,
    };

    let room = panel.body_rows();
    let cols = panel.content();
    let count = z.picker.visible_len();
    if count == 0 {
        return panel.draw(Vec::new());
    }

    let (list_rows, preview_rows) = split(room);
    let children = list_rows / CHILD;
    z.picker.settle_scroll(children);
    let top = z.picker.scroll();

    let mut body: Vec<Line<'static>> = Vec::with_capacity(room);
    let shown = children.min(count - top);
    for i in top..top + shown {
        let Some(row) = z.picker.row_at(i) else {
            continue;
        };
        body.extend(row_lines(row, i == z.picker.selected(), &accent, lang));
    }
    if preview_rows == 0 {
        return panel.draw(body);
    }

    // The list keeps its own band whatever it holds, so the seam never rides up and down.
    while body.len() < list_rows {
        body.push(Line::default());
    }
    body.push(Line::default());
    body.push(divider(cols));
    body.push(Line::default());
    body.extend(preview(z, preview_rows, &accent, lang));
    panel.draw(body)
}

// The body, cut into the list's share and the preview's, with the seam that belongs to neither.
fn split(room: usize) -> (usize, usize) {
    if room < CHILD + SEAM + FLOOR {
        return (room, 0);
    }
    let list = (room / 2).max(CHILD) / CHILD * CHILD;
    (list, room - list - SEAM)
}

fn empty(z: &HubZone, lang: Lang) -> Option<Line<'static>> {
    if let Some(error) = z.error.as_deref() {
        let word = text(lang, "hub_read_failed", json!({"detail": error}));
        return Some(Line::from(fg(word, fixed::ERR)));
    }
    if z.picker.visible_len() > 0 {
        return None;
    }
    let key = if z.loaded {
        "hub_empty"
    } else {
        "hub_empty_loading"
    };
    Some(Line::from(fg(text(lang, key, json!({})), fixed::MUTED)))
}

// The three rows of one child: its title, its figures, then air.
fn row_lines(row: &Row, selected: bool, accent: &Accent, lang: Lang) -> Vec<Line<'static>> {
    let cursor = if selected { "> " } else { "  " };
    let cursor_color = if selected {
        accent.color()
    } else {
        fixed::MUTED
    };
    // A running child carries the live color; a finished one is grey.
    let title_color = if row.running {
        accent.color()
    } else if selected {
        fixed::BODY
    } else {
        fixed::MUTED
    };
    let head = vec![fg(cursor, cursor_color), bold(title(row), title_color)];

    let mut meta: Vec<Span<'static>> = vec![fg("  ", fixed::MUTED)];
    let dot = || fg(" · ", fixed::MUTED);
    meta.push(fg(
        text(lang, "hub_rounds", json!({"n": row.rounds})),
        fixed::DIM,
    ));
    meta.push(dot());
    meta.push(fg(byte_size(row.bytes.max(0) as u64), fixed::DIM));
    if let Some(cwd) = row.cwd.as_deref() {
        meta.push(dot());
        meta.push(fg(short(cwd), fixed::DIM));
    }
    vec![Line::from(head), Line::from(meta), Line::default()]
}

// The chosen child's blocks, the one under the preview's cursor marked.
fn preview(z: &HubZone, rows: usize, accent: &Accent, lang: Lang) -> Vec<Line<'static>> {
    if rows == 0 {
        return Vec::new();
    }
    let ids = z.ids_of();
    if ids.is_empty() {
        let word = text(lang, "hub_preview_empty", json!({}));
        return vec![Line::from(fg(word, fixed::DIM))];
    }
    let cursor = z.cursor_at();
    let at = cursor
        .and_then(|id| ids.iter().position(|each| *each == id))
        .unwrap_or(ids.len() - 1);
    // The window ends at the cursor and reaches back: a reader follows the newest block.
    let start = at.saturating_sub(rows.saturating_sub(1));
    ids[start..=at]
        .iter()
        .map(|id| match z.blocks.get(id) {
            Some(block) => paint(block, Some(*id) == cursor, accent, lang),
            None => Line::from(fg(format!("  #{id}"), fixed::DIM)),
        })
        .collect()
}

// One block: its role, then the first line of what it says.
fn paint(block: &Block, on: bool, accent: &Accent, lang: Lang) -> Line<'static> {
    let (role, rest) = split_role(&block.text);
    let role = role_label(role, lang);
    let mut spans = vec![fg(if on { "> " } else { "  " }, fixed::DIM)];
    if !role.is_empty() {
        spans.push(bold(role, role_color(&block.kind, accent)));
        spans.push(fg(": ", fixed::DIM));
    }
    spans.push(fg(rest.to_string(), fixed::BODY));
    Line::from(spans)
}

// Every key the page answers to; the first three lead because a narrow frame keeps the front.
fn hints(lang: Lang, peek: bool) -> Vec<Hint> {
    let enter = if peek { "hint_back" } else { "hint_peek" };
    make_hints(
        lang,
        &[
            ("↑↓", "hint_select"),
            ("Enter", enter),
            ("Esc", "hint_back"),
            ("Ctrl+X", "hint_interrupt"),
            ("PgUp/PgDn", "hint_page"),
            ("Home/End", "hint_ends"),
        ],
    )
}
