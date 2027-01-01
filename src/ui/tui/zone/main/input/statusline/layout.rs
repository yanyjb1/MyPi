// Statusline row layout: groups, connectors, priority dropping and width fitting.

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::super::Ctx;
use super::deco::{self, Deco};
use super::theme::{Slot, StatusTheme};

pub(super) const PRIORITY_BASE: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Flex,
    Right,
}

impl Side {
    const fn rank(self) -> u8 {
        match self {
            Side::Left => 0,
            Side::Flex => 1,
            Side::Right => 2,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Entry {
    pub side: Side,
    pub order: u8,
    pub priority: u8,
}

pub struct StatusLine {
    rows: Vec<(Entry, Deco)>,
}

impl StatusLine {
    pub fn new() -> Self {
        let mut rows = deco::row();
        rows.sort_by_key(|(entry, _)| (entry.side.rank(), entry.order));
        Self { rows }
    }

    pub fn step_spinner(&mut self) {
        for (_, deco) in &mut self.rows {
            deco.step_spinner();
        }
    }

    pub fn mark_git_dirty(&mut self) {
        for (_, deco) in &mut self.rows {
            deco.mark_git_dirty();
        }
    }

    pub fn tick(&mut self, ctx: &Ctx) -> bool {
        self.rows
            .iter_mut()
            .fold(false, |changed, (_, d)| changed | d.tick(ctx))
    }

    pub fn render(&self, t: &StatusTheme, width: u16, ctx: &Ctx) -> Line<'static> {
        let w = width as usize;
        let mut kept = vec![true; self.rows.len()];
        loop {
            if width_of(&assemble(&self.rows, &kept, t, Flex::Min, ctx)) <= w {
                break;
            }
            let Some(i) = victim(&self.rows, &kept) else {
                break;
            };
            kept[i] = false;
        }
        let fixed = width_of(&assemble(&self.rows, &kept, t, Flex::Omit, ctx));
        let spans = assemble(
            &self.rows,
            &kept,
            t,
            Flex::Exact(w.saturating_sub(fixed)),
            ctx,
        );
        Line::from(fit_width(spans, w))
    }
}

#[derive(Debug, Clone, Copy)]
enum Flex {
    Min,
    Omit,
    Exact(usize),
}

fn victim(rows: &[(Entry, Deco)], kept: &[bool]) -> Option<usize> {
    let mut best: Option<(u8, usize)> = None;
    for (i, (entry, _)) in rows.iter().enumerate() {
        if !kept[i] || entry.priority == PRIORITY_BASE {
            continue;
        }
        if best.is_none_or(|(p, _)| entry.priority < p) {
            best = Some((entry.priority, i));
        }
    }
    best.map(|(_, i)| i)
}

fn assemble(
    rows: &[(Entry, Deco)],
    kept: &[bool],
    t: &StatusTheme,
    flex: Flex,
    ctx: &Ctx,
) -> Vec<Span<'static>> {
    let mut out = vec![
        t.fg("+", Slot::Accent),
        t.fg("--", Slot::Accent),
        t.on_capsule(" "),
    ];
    let mut any_left = false;
    for (i, (entry, deco)) in rows.iter().enumerate() {
        if !kept[i] || entry.side != Side::Left {
            continue;
        }
        let spans = deco.render(t, None, ctx);
        if spans.is_empty() {
            continue;
        }
        if any_left {
            out.push(t.sep(" > "));
        }
        out.extend(spans);
        any_left = true;
    }

    let flexes: Vec<&Deco> = rows
        .iter()
        .enumerate()
        .filter(|(i, (e, _))| kept[*i] && e.side == Side::Flex)
        .map(|(_, (_, d))| d)
        .collect();
    if !flexes.is_empty() {
        if any_left {
            out.push(t.on_capsule(" "));
        }
        if !matches!(flex, Flex::Omit) {
            let mut remaining = match flex {
                Flex::Exact(n) => n,
                _ => 0,
            };
            for c in flexes {
                let spans = match flex {
                    Flex::Exact(_) => {
                        let s = c.render(t, Some(remaining), ctx);
                        remaining = remaining.saturating_sub(width_of(&s));
                        s
                    }
                    _ => c.render(t, None, ctx),
                };
                out.extend(spans);
            }
        }
    }

    let mut any_right = false;
    for (i, (entry, deco)) in rows.iter().enumerate() {
        if !kept[i] || entry.side != Side::Right {
            continue;
        }
        let spans = deco.render(t, None, ctx);
        if spans.is_empty() {
            continue;
        }
        if !any_right {
            let has_mark = ctx.data.limit > 0
                && ctx
                    .data
                    .auto_compact
                    .is_some_and(|m| m > 0 && m < ctx.data.limit);
            out.push(t.fg(if has_mark { " " } else { " | " }, Slot::Accent));
        }
        out.push(t.fg("<", Slot::Accent));
        out.push(t.on_capsule(" "));
        out.extend(spans);
        any_right = true;
    }

    out.push(t.on_capsule(" "));
    out.push(t.fg("--", Slot::Accent));
    out.push(t.fg("+", Slot::Accent));
    out
}

fn width_of(spans: &[Span<'static>]) -> usize {
    spans.iter().map(|s| s.content.width()).sum()
}

fn fit_width(spans: Vec<Span<'static>>, w: usize) -> Vec<Span<'static>> {
    let used = width_of(&spans);
    if used <= w {
        let mut out = spans;
        out.push(Span::styled(" ".repeat(w - used), Style::new()));
        return out;
    }
    let mut out = Vec::new();
    let mut acc = 0usize;
    for s in spans {
        let sw = s.content.width();
        if acc + sw <= w {
            acc += sw;
            out.push(s);
        } else {
            let mut kept = String::new();
            for ch in s.content.chars() {
                let cw = ch.to_string().width();
                if acc + cw > w {
                    break;
                }
                kept.push(ch);
                acc += cw;
            }
            out.push(Span::styled(kept, s.style));
            break;
        }
    }
    out
}
