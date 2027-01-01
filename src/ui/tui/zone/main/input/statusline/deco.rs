// All statusline decorations: activity spinner, model pill, cwd, git status, cost, usage gauge, session name.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui::text::Span;
use unicode_width::UnicodeWidthStr;

use super::layout::{Entry, PRIORITY_BASE, Side};
use super::theme::{Slot, StatusTheme};
use crate::git::GitStatus;
use crate::ui::tui::text::glyphs::SPINNER;
use crate::ui::tui::text::short;
use crate::ui::tui::zone::main::input::Ctx;

const DEFAULT_SCAN: Duration = Duration::from_secs(3);
const NAMELESS: &str = "MyPi";

#[derive(Default)]
pub(super) struct Git {
    status: Option<GitStatus>,
    dir: PathBuf,
    at: Option<Instant>,
    dirty: bool,
    scanned: bool,
}

pub(super) enum Deco {
    Activity(usize),
    Model,
    Cwd,
    Git(Git),
    Cost,
    Usage,
    Session,
}

pub(super) fn row() -> Vec<(Entry, Deco)> {
    vec![
        (
            Entry {
                side: Side::Left,
                order: 0,
                priority: PRIORITY_BASE,
            },
            Deco::Activity(0),
        ),
        (
            Entry {
                side: Side::Left,
                order: 10,
                priority: 80,
            },
            Deco::Model,
        ),
        (
            Entry {
                side: Side::Left,
                order: 20,
                priority: 40,
            },
            Deco::Cwd,
        ),
        (
            Entry {
                side: Side::Left,
                order: 30,
                priority: 55,
            },
            Deco::Git(Git::default()),
        ),
        (
            Entry {
                side: Side::Left,
                order: 40,
                priority: PRIORITY_BASE,
            },
            Deco::Cost,
        ),
        (
            Entry {
                side: Side::Flex,
                order: 10,
                priority: 30,
            },
            Deco::Usage,
        ),
        (
            Entry {
                side: Side::Right,
                order: 0,
                priority: PRIORITY_BASE,
            },
            Deco::Session,
        ),
    ]
}

impl Deco {
    pub(super) fn step_spinner(&mut self) {
        if let Deco::Activity(frame) = self {
            *frame = (*frame + 1) % SPINNER.len();
        }
    }

    pub(super) fn mark_git_dirty(&mut self) {
        if let Deco::Git(g) = self {
            g.dirty = true;
        }
    }

    pub(super) fn tick(&mut self, ctx: &Ctx) -> bool {
        let Deco::Git(g) = self else {
            return false;
        };
        if ctx.data.cwd.is_empty() {
            return false;
        }
        let dir = PathBuf::from(&ctx.data.cwd);
        if dir != g.dir {
            g.dir = dir;
            g.status = None;
            g.scanned = false;
            g.dirty = true;
        }
        let interval = ctx.data.git_scan.unwrap_or(DEFAULT_SCAN);
        if g.at.is_some_and(|at| at.elapsed() < interval) && !g.dirty {
            return false;
        }
        g.status = crate::git::snapshot(&g.dir);
        g.at = Some(Instant::now());
        g.scanned = true;
        g.dirty = false;
        true
    }

    pub(super) fn render(
        &self,
        t: &StatusTheme,
        budget: Option<usize>,
        ctx: &Ctx,
    ) -> Vec<Span<'static>> {
        match self {
            Deco::Activity(frame) => {
                if ctx.data.busy {
                    vec![t.capsule(SPINNER[*frame].to_string(), t.get(Slot::Accent))]
                } else {
                    vec![t.capsule("π", t.get(Slot::Muted))]
                }
            }
            Deco::Model => {
                let Some(name) = ctx.data.model.as_deref() else {
                    return Vec::new();
                };
                let tag = match ctx.data.takes_effort() {
                    false => "M",
                    true if ctx.data.effort.is_empty() => "auto",
                    true => ctx.data.effort.as_str(),
                };
                let text = match ctx.data.provider.as_deref() {
                    Some(provider) => format!("[{tag}] {name} ({provider})"),
                    None => format!("[{tag}] {name}"),
                };
                vec![t.capsule(text, t.get(Slot::Accent))]
            }
            Deco::Cwd => {
                if ctx.data.cwd.is_empty() {
                    return Vec::new();
                }
                let marker = if ctx.data.temporary { "[T]" } else { "[D]" };
                vec![t.capsule(
                    format!("{marker} {}", short(&ctx.data.cwd)),
                    t.get(Slot::Text),
                )]
            }
            Deco::Git(g) => render_git(g, t, budget, ctx),
            Deco::Cost => vec![t.capsule(ctx.data.money.text(), t.get(Slot::Gold))],
            Deco::Usage => render_usage(t, budget, ctx),
            Deco::Session => {
                let name = ctx.data.name.as_deref().unwrap_or(NAMELESS);
                vec![t.capsule(name, t.get(Slot::Accent))]
            }
        }
    }
}

fn render_git(g: &Git, t: &StatusTheme, budget: Option<usize>, ctx: &Ctx) -> Vec<Span<'static>> {
    let Some(status) = g.status.as_ref() else {
        if ctx.data.cwd.is_empty() || g.scanned {
            return Vec::new();
        }
        return vec![t.capsule("@ ?", t.get(Slot::Muted))];
    };
    let mut out = Vec::new();
    if let Some(b) = status.branch.as_deref() {
        let color = if status.unstaged == 0 && status.staged == 0 {
            t.get(Slot::GitClean)
        } else {
            t.get(Slot::GitDirty)
        };
        out.push(t.capsule(format!("@ {b}"), color));
    }
    if budget.is_some_and(|w| w < 16) {
        return out;
    }
    for (marker, n, color) in [
        (" ?", status.unstaged, t.get(Slot::Gold)),
        (" +", status.staged, t.get(Slot::GitClean)),
    ] {
        if n > 0 {
            out.push(t.on_capsule(marker));
            out.push(t.capsule(n.to_string(), color));
        }
    }
    out
}

fn render_usage(t: &StatusTheme, budget: Option<usize>, ctx: &Ctx) -> Vec<Span<'static>> {
    let (now, estimated) = if let Some(tokens) = ctx.data.context.tokens {
        (tokens, ctx.data.context.estimated)
    } else if let Some(floor) = ctx.data.baseline {
        (floor, true)
    } else {
        (0, false)
    };
    let limit = ctx.data.limit;
    let pct = if limit > 0 {
        (now.min(limit) as f64 / limit as f64 * 100.0).min(100.0)
    } else {
        0.0
    };
    let pct_txt = if estimated {
        format!("~{pct:.1}%")
    } else {
        format!("{pct:.1}%")
    };
    let denom = if limit == 0 {
        ":?".to_string()
    } else {
        format!(":{}", fmt_tokens(limit))
    };
    let overhead = 1 + pct_txt.width() + denom.width();
    let cells = budget.unwrap_or(overhead + 8).max(overhead + 1);
    let dash_w = cells - overhead;
    let used = if dash_w > 0 {
        (pct as usize * dash_w / 100).clamp(1, dash_w)
    } else {
        0
    };
    let plain_rest = dash_w - used;
    let mark = if limit > 0 && dash_w > 0 {
        ctx.data
            .auto_compact
            .filter(|&m| m > 0 && m < limit)
            .map(|m| ((m as f64 / limit as f64) * dash_w as f64).round() as usize)
            .map(|pos| pos.min(dash_w - 1))
    } else {
        None
    };
    let mut out = vec![t.fg(">", Slot::Accent)];
    push_bar(&mut out, t, used, mark, true);
    out.push(t.fg(pct_txt, Slot::Accent));
    let rest_mark = mark.and_then(|pos| pos.checked_sub(used));
    push_bar(&mut out, t, plain_rest, rest_mark, false);
    out.push(t.fg(denom, Slot::Accent));
    out
}

fn push_bar(
    out: &mut Vec<Span<'static>>,
    t: &StatusTheme,
    len: usize,
    mark: Option<usize>,
    filled: bool,
) {
    if len == 0 {
        return;
    }
    let dash = |n: usize| {
        if filled {
            t.fg("-".repeat(n), Slot::Accent)
        } else {
            t.plain("-".repeat(n))
        }
    };
    let Some(pos) = mark.filter(|&p| p < len) else {
        out.push(dash(len));
        return;
    };
    if pos > 0 {
        out.push(dash(pos));
    }
    out.push(t.fg("|", if filled { Slot::Accent } else { Slot::Gold }));
    if pos + 1 < len {
        out.push(dash(len - pos - 1));
    }
}

fn fmt_tokens(n: u64) -> String {
    for (unit, suffix) in [(1_000_000.0, 'M'), (1_000.0, 'K')] {
        if n as f64 >= unit {
            let v = n as f64 / unit;
            return if v.fract() == 0.0 {
                format!("{}{suffix}", v as u64)
            } else {
                format!("{v:.1}{suffix}")
            };
        }
    }
    n.to_string()
}
