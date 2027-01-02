// The tree page: the page chassis, filled with one row per block.

use std::collections::HashSet;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use serde_json::json;
use unicode_width::UnicodeWidthStr;

use super::layout::{COL_STEP, RowGeom};
use super::source::Row;
use super::zone::TreeZone;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::text::clip;
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::TermSize;
use crate::ui::tui::zone::page::{
    Filter, Hint, Panel, bold, fg, hints as make_hints, role_color, role_label, split_role, text,
};

const BAR: char = '│';
const TEE: char = '├';
const CORNER: char = '└';
const DASH: char = '─';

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
    settle_scroll(z, rows);
    let top = z.picker.scroll();
    let end = (top + rows).min(z.picker.visible_len());
    let active_levels = compute_active_levels(&z.picker, top, end);

    let mut body = Vec::with_capacity(rows);
    for i in top..end {
        if body.len() >= rows {
            break;
        }
        let Some(row) = z.picker.row_at(i) else {
            continue;
        };
        let on = i == z.picker.selected();
        let expanded = row.kind == "user" && z.expanded.contains(&row.block_id);
        let levels = active_levels.get(i - top).map(Vec::as_slice).unwrap_or(&[]);
        for line in paint_row(row, cols, lang, &accent, expanded, levels) {
            body.push(highlight(line, on, cols));
            if body.len() >= rows {
                break;
            }
        }
    }
    panel.draw(body)
}

// Compute, for each visible row in `top..end`, which indent levels carry a vertical trunk leading down to an active row.
fn compute_active_levels(
    picker: &crate::ui::tui::zone::page::Picker<Row>,
    top: usize,
    end: usize,
) -> Vec<Vec<usize>> {
    let total = picker.visible_len();
    if top >= end || total == 0 {
        return Vec::new();
    }
    let mut out = vec![Vec::new(); end - top];
    let mut active_trunk: HashSet<usize> = HashSet::new();
    for i in (top..total).rev() {
        let Some(row) = picker.row_at(i) else {
            continue;
        };
        if i < end {
            let mut levels: Vec<usize> = active_trunk
                .iter()
                .copied()
                .filter(|&l| l < row.geom.indent)
                .collect();
            levels.sort_unstable();
            out[i - top] = levels;
        }
        active_trunk.retain(|&l| l < row.geom.indent);
        if let Some(conn_level) = row.geom.connector_level() {
            match row.geom.connector {
                Some(true) => {
                    if row.current {
                        active_trunk.insert(conn_level);
                    } else {
                        active_trunk.remove(&conn_level);
                    }
                }
                Some(false) => {
                    if row.current {
                        active_trunk.insert(conn_level);
                    }
                }
                None => {}
            }
        }
    }
    out
}

// Visual line count of one row: expanded user messages take one line per original newline.
fn row_height(row: &Row, expanded: &HashSet<i64>) -> usize {
    if row.kind == "user"
        && expanded.contains(&row.block_id)
        && let Some(raw) = row.body.as_deref()
    {
        return raw.split('\n').count().max(1);
    }
    1
}

// Keep the selected row visible inside a viewport of `budget` screen rows, accounting for inline expansion.
pub(super) fn settle_scroll(z: &mut TreeZone, budget: usize) {
    let total = z.picker.visible_len();
    if total == 0 {
        z.picker.set_scroll(0);
        return;
    }
    let budget = budget.max(1);
    let selected = z.picker.selected().min(total - 1);
    let mut top = z.picker.scroll().min(selected);
    let mut used = 0usize;
    for i in top..=selected {
        if let Some(row) = z.picker.row_at(i) {
            used += row_height(row, &z.expanded);
        }
    }
    while top < selected && used > budget {
        if let Some(row) = z.picker.row_at(top) {
            used = used.saturating_sub(row_height(row, &z.expanded));
        }
        top += 1;
    }
    z.picker.set_scroll(top);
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
            ("Ctrl+O", "hint_expand_user"),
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

// Prefix: ancestor bars, this level's connector and indent blanks, coloring active trunks with the theme accent.
fn prefix(
    geom: &RowGeom,
    spans: &mut Vec<Span<'static>>,
    muted: Style,
    accent: Style,
    current: bool,
    active_levels: &[usize],
) {
    let conn_level = geom.connector_level();
    let mut run = String::new();
    let mut run_style: Option<Style> = None;
    let flush =
        |spans: &mut Vec<Span<'static>>, run: &mut String, run_style: &mut Option<Style>| {
            if !run.is_empty() {
                let text = std::mem::take(run);
                match run_style.take() {
                    Some(style) => spans.push(Span::styled(text, style)),
                    None => spans.push(Span::raw(text)),
                }
            }
        };
    for i in 0..geom.prefix_cols() {
        let level = i / COL_STEP;
        let pos = i % COL_STEP;
        let piece = if let Some(show) = geom.gutter(level) {
            (pos == 0 && show).then(|| {
                let s = if active_levels.contains(&level) {
                    accent
                } else {
                    muted
                };
                (BAR, s)
            })
        } else if conn_level == Some(level) {
            match pos {
                0 => {
                    let is_last = geom.connector == Some(true);
                    let ch = if is_last { CORNER } else { TEE };
                    let s = if current || (!is_last && active_levels.contains(&level)) {
                        accent
                    } else {
                        muted
                    };
                    Some((ch, s))
                }
                1 => Some((DASH, if current { accent } else { muted })),
                _ => None,
            }
        } else {
            None
        };
        let next_style = piece.map(|(_, s)| s);
        let ch = piece.map_or(' ', |(c, _)| c);
        if run_style != next_style {
            flush(spans, &mut run, &mut run_style);
            run_style = next_style;
        }
        run.push(ch);
    }
    flush(spans, &mut run, &mut run_style);
}

// Continuation prefix for extra lines of an expanded row: keeps ancestor bars and ongoing sibling trunk.
fn continuation_prefix(
    geom: &RowGeom,
    spans: &mut Vec<Span<'static>>,
    muted: Style,
    accent: Style,
    active_levels: &[usize],
) {
    let conn_level = geom.connector_level();
    let mut run = String::new();
    let mut run_style: Option<Style> = None;
    let flush =
        |spans: &mut Vec<Span<'static>>, run: &mut String, run_style: &mut Option<Style>| {
            if !run.is_empty() {
                let text = std::mem::take(run);
                match run_style.take() {
                    Some(style) => spans.push(Span::styled(text, style)),
                    None => spans.push(Span::raw(text)),
                }
            }
        };
    for i in 0..geom.prefix_cols() {
        let level = i / COL_STEP;
        let pos = i % COL_STEP;
        let draw_bar = pos == 0
            && (geom.gutter(level) == Some(true)
                || (conn_level == Some(level) && geom.connector == Some(false)));
        let next_style = draw_bar.then(|| {
            if active_levels.contains(&level) {
                accent
            } else {
                muted
            }
        });
        let ch = if draw_bar { BAR } else { ' ' };
        if run_style != next_style {
            flush(spans, &mut run, &mut run_style);
            run_style = next_style;
        }
        run.push(ch);
    }
    flush(spans, &mut run, &mut run_style);
}

// Render one row, expanding user messages inline line-by-line without wrapping when toggled on.
fn paint_row(
    row: &Row,
    cols: usize,
    lang: Lang,
    accent: &Accent,
    expanded: bool,
    active_levels: &[usize],
) -> Vec<Line<'static>> {
    if !expanded {
        return vec![paint(row, cols, lang, accent, active_levels)];
    }
    let Some(raw) = row.body.as_deref() else {
        return vec![paint(row, cols, lang, accent, active_levels)];
    };
    let raw_lines: Vec<&str> = raw.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    if raw_lines.len() <= 1 {
        return vec![paint(row, cols, lang, accent, active_levels)];
    }
    let muted = Style::new().fg(fixed::TREE_AXIS);
    let accent_style = accent.style();
    let (role, _) = split_role(&row.text);
    let role = role_label(role, lang);
    let color = role_color(&row.kind, accent);
    let role_cols = role.as_str().width() + 2;

    let mut out = Vec::with_capacity(raw_lines.len());
    for (idx, raw_line) in raw_lines.into_iter().enumerate() {
        let mut spans: Vec<Span<'static>> = Vec::new();
        if idx == 0 {
            prefix(
                &row.geom,
                &mut spans,
                muted,
                accent_style,
                row.current,
                active_levels,
            );
        } else {
            continuation_prefix(&row.geom, &mut spans, muted, accent_style, active_levels);
        }
        let used: usize = spans.iter().map(|s| s.content.width()).sum();
        let body_cols = cols.saturating_sub(used).max(1);
        if !role.is_empty() && role_cols + 1 < body_cols {
            if idx == 0 {
                spans.push(bold(role.clone(), color));
                spans.push(Span::raw(": "));
            } else {
                spans.push(Span::raw(" ".repeat(role_cols)));
            }
            spans.push(fg(clip(raw_line, body_cols - role_cols), fixed::BODY));
        } else {
            spans.push(fg(clip(raw_line, body_cols), fixed::BODY));
        }
        out.push(Line::from(spans));
    }
    out
}

// Prefix plus the block text, truncated to the column width.
fn paint(
    row: &Row,
    cols: usize,
    lang: Lang,
    accent: &Accent,
    active_levels: &[usize],
) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    prefix(
        &row.geom,
        &mut spans,
        Style::new().fg(fixed::TREE_AXIS),
        accent.style(),
        row.current,
        active_levels,
    );

    let used: usize = spans.iter().map(|s| s.content.width()).sum();
    let body_cols = cols.saturating_sub(used).max(1);
    let (role, rest) = split_role(&row.text);
    let role = role_label(role, lang);
    let color = role_color(&row.kind, accent);
    let role_cols = role.as_str().width() + 2;

    if !role.is_empty() && role_cols + 1 < body_cols {
        spans.push(bold(role, color));
        spans.push(Span::raw(": "));
        spans.push(fg(clip(rest, body_cols - role_cols), fixed::BODY));
    } else {
        spans.push(bold(clip(&row.text, body_cols), color));
    }
    Line::from(spans)
}

// Everything the filter can match on: the role as the page writes it, and the summary.
pub(super) fn haystack(row: &Row, lang: Lang) -> String {
    let (role, rest) = split_role(&row.text);
    format!("{} {rest}", role_label(role, lang)).to_lowercase()
}
