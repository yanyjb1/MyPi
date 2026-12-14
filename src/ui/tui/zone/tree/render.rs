// The tree page: the page chassis, filled with one row per block.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use serde_json::json;
use unicode_width::UnicodeWidthStr;

use super::layout::{COL_STEP, RowGeom};
use super::source::Row;
use super::zone::TreeZone;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::TermSize;
use crate::ui::tui::zone::page::{
    Filter, Hint, Panel, bold, fg, hints as make_hints, role_color, role_label, split_role, text,
};

const BAR: char = '│';
const TEE: char = '├';
const CORNER: char = '└';
const DASH: char = '─';
const ELLIPSIS: char = '…';

pub(super) fn lines(z: &mut TreeZone) -> Vec<Line<'static>> {
    let Some(size) = z.size else {
        return Vec::new();
    };
    let lang = z.lang;
    let accent = z.shared.palette.get();
    let scope = text(
        lang,
        if z.only_user {
            "tree_scope_user"
        } else {
            "tree_scope_all"
        },
        json!({}),
    );
    let title = text(
        lang,
        "tree_title",
        json!({"count": z.picker.visible_len(), "turns": z.structure.turns().count(), "scope": scope}),
    );

    let panel = Panel {
        size,
        title,
        filter: Some(Filter {
            text: z.picker.filter().to_string(),
            placeholder: text(lang, "tree_filter_hint", json!({})),
            caption: text(lang, "tree_filter_caption", json!({})),
        }),
        note: None,
        extra: Vec::new(),
        empty: empty(z, lang),
        hints: hints(lang, z.cherish, z.only_user),
        accent,
    };

    let rows = panel.body_rows();
    let cols = panel.content();
    z.picker.settle_scroll(rows);
    let top = z.picker.scroll();
    let shown = rows.min(z.picker.visible_len().saturating_sub(top));

    let mut body = Vec::with_capacity(shown);
    for i in top..top + shown {
        let Some(row) = z.picker.row_at(i) else {
            continue;
        };
        let line = paint(row, cols, lang, &accent);
        body.push(highlight(line, i == z.picker.selected(), cols));
    }
    panel.draw(body)
}

fn empty(z: &TreeZone, lang: Lang) -> Option<Line<'static>> {
    if z.picker.visible_len() > 0 {
        return None;
    }
    let key = if z.picker.filter().is_empty() {
        "tree_empty"
    } else {
        "tree_empty_filtered"
    };
    Some(Line::from(fg(text(lang, key, json!({})), fixed::MUTED)))
}

// Every key the tree answers to; the first three lead because a narrow terminal drops the tail.
pub(super) fn hints(lang: Lang, cherish: bool, only_user: bool) -> Vec<Hint> {
    let (enter, shift) = if cherish {
        ("hint_focus", "hint_rewind")
    } else {
        ("hint_rewind", "hint_focus")
    };
    let tab = if only_user {
        "hint_all_blocks"
    } else {
        "hint_only_user"
    };
    make_hints(
        lang,
        &[
            ("↑↓", "hint_select"),
            ("Enter", enter),
            ("Esc", "hint_back"),
            ("PgUp/PgDn", "hint_page"),
            ("Home/End", "hint_ends"),
            ("Shift+Enter", shift),
            ("Tab", tab),
            ("Ctrl+U", "hint_clear"),
        ],
    )
}

pub(super) fn body_rows(size: TermSize, hints: &[Hint]) -> usize {
    crate::ui::tui::zone::page::body_rows(size, true, false, 0, hints)
}

// Inverts the whole row, keeping its colors.
fn highlight(line: Line<'static>, on: bool, cols: usize) -> Line<'static> {
    if !on {
        return line;
    }
    let used = line.width();
    let mut spans = line.spans;
    if used < cols {
        spans.push(Span::raw(" ".repeat(cols - used)));
    }
    Line::from(spans).style(Style::new().add_modifier(Modifier::REVERSED))
}

// Prefix: ancestor bars, this level's connector and indent blanks.
fn prefix(geom: &RowGeom, spans: &mut Vec<Span<'static>>, axis: Style) {
    let conn_level = geom.connector_level();
    let mut bars = String::new();
    let mut blanks = String::new();
    for i in 0..geom.prefix_cols() {
        let level = i / COL_STEP;
        let pos = i % COL_STEP;
        let ch = if let Some(show) = geom.gutter(level) {
            (pos == 0 && show).then_some(BAR)
        } else if conn_level == Some(level) {
            match pos {
                0 => Some(if geom.connector == Some(true) {
                    CORNER
                } else {
                    TEE
                }),
                1 => Some(DASH),
                _ => None,
            }
        } else {
            None
        };
        match ch {
            Some(c) => {
                if !blanks.is_empty() {
                    spans.push(Span::raw(std::mem::take(&mut blanks)));
                }
                bars.push(c);
            }
            None => {
                if !bars.is_empty() {
                    spans.push(Span::styled(std::mem::take(&mut bars), axis));
                }
                blanks.push(' ');
            }
        }
    }
    if !blanks.is_empty() {
        spans.push(Span::raw(blanks));
    }
    if !bars.is_empty() {
        spans.push(Span::styled(bars, axis));
    }
}

// Prefix plus the block text, truncated to the column width.
fn paint(row: &Row, cols: usize, lang: Lang, accent: &Accent) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    prefix(&row.geom, &mut spans, Style::new().fg(fixed::TREE_AXIS));

    let used: usize = spans.iter().map(|s| s.content.width()).sum();
    let body_cols = cols.saturating_sub(used).max(1);
    let (role, rest) = split_role(&row.text);
    let role = role_label(role, lang);
    let color = role_color(&row.kind, accent);
    let role_cols = role.as_str().width() + 2;

    if !role.is_empty() && role_cols + 1 < body_cols {
        spans.push(bold(role, color));
        spans.push(Span::raw(": "));
        spans.push(fg(fit(rest, body_cols - role_cols), fixed::BODY));
    } else {
        spans.push(bold(fit(&row.text, body_cols), color));
    }
    Line::from(spans)
}

// Everything the filter can match on: the role as the page writes it, and the summary.
pub(super) fn haystack(row: &Row, lang: Lang) -> String {
    let (role, rest) = split_role(&row.text);
    format!("{} {rest}", role_label(role, lang)).to_lowercase()
}

// Truncates to `max` displayed columns, appending the ellipsis when cut.
fn fit(s: &str, max: usize) -> String {
    if s.width() <= max {
        return s.to_string();
    }
    let (mut cut, _) = crate::ui::tui::text::take_width(s, max.saturating_sub(1));
    cut.push(ELLIPSIS);
    cut
}
