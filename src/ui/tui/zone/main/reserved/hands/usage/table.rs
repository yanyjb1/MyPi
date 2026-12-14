// The usage table: which columns this width holds, how wide each one is, and how a row is drawn.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::super::render::{self, Grid, muted};
use super::intake::{Row, UsagePanel};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::text::display_width;
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::main::input::Currency;
use crate::ui::tui::zone::main::num;
use crate::ui::tui::zone::main::reserved::hand::window_start;

const GAP: usize = 2;
const SECTION_FIXED: usize = 1;
const COLS: usize = 5;

fn headers(lang: Lang, short: bool) -> [&'static str; COLS] {
    match (lang, short) {
        (Lang::En, false) => ["Total", "Input", "Output", "CacheRead", "CacheWrite"],
        (Lang::En, true) => ["To", "In", "Ou", "CR", "CW"],
        (Lang::Zh, _) => ["合计", "输入", "输出", "缓存读", "缓存写"],
    }
}

fn label_head(lang: Lang, short: bool) -> &'static str {
    match (lang, short) {
        (Lang::En, true) => "Mo",
        (Lang::En, false) => "Model",
        (Lang::Zh, _) => "模型",
    }
}

fn cell(panel: &UsagePanel, row: &Row, col: usize, percent: bool) -> String {
    if col == 0 {
        return if row.priced {
            num::money(panel.total_of(row), panel.currency.symbol())
        } else {
            "—".to_string()
        };
    }
    let part = match col {
        1 => row.input(),
        2 => row.completion,
        3 => row.cached,
        _ => row.written,
    };
    if !percent {
        return num::exact(part, panel.lang);
    }
    let share = match row.total() {
        0 => 0.0,
        denom => part as f64 / denom as f64 * 100.0,
    };
    format!("{share:.1}%")
}

fn numeric(panel: &UsagePanel, percent: bool, heads: [&'static str; COLS]) -> [usize; COLS] {
    let mut out = heads.map(display_width);
    for row in panel.drawn() {
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = (*slot).max(display_width(&cell(panel, row, i, percent)));
        }
    }
    out
}

fn label_width(panel: &UsagePanel, named: bool) -> usize {
    panel
        .drawn()
        .map(|row| {
            if named {
                display_width(&row.named())
            } else {
                display_width(&row.address)
            }
        })
        .fold(display_width(label_head(panel.lang, false)), usize::max)
}

#[derive(Debug, Clone)]
struct Plan {
    label: usize,
    widths: [Option<usize>; COLS],
    headers: [&'static str; COLS],
    short: bool,
    named: bool,
    percent: bool,
}

impl Plan {
    fn block(&self) -> usize {
        let (sum, cols) = self
            .widths
            .iter()
            .flatten()
            .fold((self.label, 0), |(s, c), w| (s + w, c + 1));
        sum + GAP * cols
    }

    fn try_fit(
        natural: usize,
        widths: &[usize; COLS],
        keep: [bool; COLS],
        headers: [&'static str; COLS],
        short: bool,
        named: bool,
        percent: bool,
        width: usize,
    ) -> Option<Plan> {
        let (sum, cols) = widths
            .iter()
            .enumerate()
            .filter(|(i, _)| keep[*i])
            .fold((0, 0), |(s, c), (_, w)| (s + w, c + 1));
        (sum + GAP * cols + natural <= width).then(|| Plan {
            label: natural,
            widths: std::array::from_fn(|i| keep[i].then_some(widths[i])),
            headers,
            short,
            named,
            percent,
        })
    }

    fn pick(panel: &UsagePanel, width: usize) -> Plan {
        let width = width.max(1);
        let full = headers(panel.lang, false);
        let short = headers(panel.lang, true);
        let all = [true; COLS];
        let room = numeric(panel, panel.brief, full);
        if let Some(p) = Self::try_fit(
            label_width(panel, false),
            &room,
            all,
            full,
            false,
            false,
            panel.brief,
            width,
        ) {
            return p;
        }
        let named_w = label_width(panel, true);
        let pct = numeric(panel, true, full);
        if let Some(p) = Self::try_fit(named_w, &pct, all, full, false, true, true, width) {
            return p;
        }
        let (headers, widths, abbrev) = match panel.lang {
            Lang::En => {
                let cut = numeric(panel, true, short);
                if let Some(p) = Self::try_fit(named_w, &cut, all, short, true, true, true, width) {
                    return p;
                }
                (short, cut, true)
            }
            Lang::Zh => (full, pct, false),
        };
        let mut keep = [true; COLS];
        for col in [4, 3, 2, 1] {
            keep[col] = false;
            if let Some(p) =
                Self::try_fit(named_w, &widths, keep, headers, abbrev, true, true, width)
            {
                return p;
            }
        }
        let rest = width.saturating_sub(widths[0] + GAP).max(1);
        Plan {
            label: named_w.min(rest),
            widths: [Some(widths[0]), None, None, None, None],
            headers,
            short: abbrev,
            named: true,
            percent: true,
        }
    }

    fn grid_row(
        &self,
        panel: &UsagePanel,
        row: Option<&Row>,
        lead: usize,
        accent: Option<&Accent>,
        selected: bool,
    ) -> Line<'static> {
        let mut widths = vec![self.label];
        let mut cells = vec![match row {
            Some(r) if self.named => r.named(),
            Some(r) => r.address.clone(),
            None => label_head(panel.lang, self.short).to_string(),
        }];
        for (i, width) in self.widths.iter().enumerate() {
            let Some(w) = width else {
                continue;
            };
            widths.push(*w);
            cells.push(match row {
                Some(r) => cell(panel, r, i, self.percent),
                None => self.headers[i].to_string(),
            });
        }
        let mut right = vec![true; widths.len()];
        right[0] = false;
        let grid = Grid {
            widths: &widths,
            right: &right,
            gap: GAP,
            lead,
        };
        match accent {
            Some(accent) => grid.row(&cells, selected, accent),
            None => grid.head(&cells),
        }
    }
}

fn rule(word: &str, block: usize) -> String {
    let word_w = display_width(word);
    if block < word_w + 6 {
        return word.to_string();
    }
    let inner = block - 2;
    let lead = ((inner - word_w) / 2) & !1;
    let tail = inner - word_w - lead;
    let alt = |n: usize, dash_first: bool| -> String {
        (0..n)
            .map(|i| if (i % 2 == 0) == dash_first { '-' } else { ' ' })
            .collect()
    };
    format!("+{}{word}{}+", alt(lead, true), alt(tail, false))
}

impl UsagePanel {
    fn total_of(&self, row: &Row) -> f64 {
        match self.currency {
            Currency::Cny => row.total_cny,
            Currency::Usd => row.total_usd,
        }
    }

    fn drawn(&self) -> impl Iterator<Item = &Row> {
        let subs: &[Row] = if self.section_len() == 0 {
            &[]
        } else {
            &self.subs
        };
        self.rows.iter().chain(subs.iter())
    }

    pub(super) fn section_len(&self) -> usize {
        if self.subs.iter().any(|row| row.total() > 0) {
            SECTION_FIXED + self.subs.len()
        } else {
            0
        }
    }

    pub(super) fn picks(&self) -> usize {
        if self.section_len() == 0 {
            self.rows.len()
        } else {
            self.rows.len() + self.subs.len()
        }
    }

    fn line_of(&self, pick: usize) -> usize {
        let main = self.rows.len();
        if pick < main {
            1 + pick
        } else {
            1 + main + SECTION_FIXED + (pick - main)
        }
    }

    fn summary(&self, plan: &Plan, avail: usize) -> [String; 2] {
        let prompt: u64 = self.rows.iter().map(|r| r.prompt).sum();
        let completion: u64 = self.rows.iter().map(|r| r.completion).sum();
        let cached: u64 = self.rows.iter().map(|r| r.cached).sum();
        let rounds: u64 = self.rows.iter().map(|r| r.rounds).sum();
        let total = prompt + completion;
        let hit = if total == 0 {
            0.0
        } else {
            cached as f64 / total as f64 * 100.0
        };
        let (token_word, hit_word) = match (self.lang, plan.short) {
            (Lang::En, false) => ("Total Token", "Cache Hit Rate"),
            (Lang::En, true) => ("TT", "CHR"),
            (Lang::Zh, _) => ("总词元", "缓存命中率"),
        };
        let figure = if plan.named {
            num::compact(total, self.lang)
        } else {
            num::exact(total, self.lang)
        };
        let counted = match (self.lang, plan.short) {
            (Lang::En, false) => format!("{rounds} rounds"),
            (Lang::En, true) => format!("{rounds} Rds"),
            (Lang::Zh, _) => format!("{rounds} 轮"),
        };
        let long = format!("{hit_word}: {hit:.2}%   {counted}");
        let second = if display_width(&long) <= avail {
            long
        } else {
            format!("{hit_word}: {hit:.2}%")
        };
        [
            render::clip(&format!("{token_word}: {figure}"), avail),
            render::clip(&second, avail),
        ]
    }

    fn body(&self, plan: &Plan, pad: &str, accent: &Accent) -> Vec<Line<'static>> {
        let mut out = Vec::new();
        let lead = pad.len();
        if self.rows.is_empty() && self.section_len() == 0 {
            let word = match self.lang {
                Lang::En => "No usage yet",
                Lang::Zh => "还没有用量",
            };
            out.push(Line::from(vec![
                Span::raw(pad.to_string()),
                Span::styled(word, Style::new().fg(fixed::MUTED)),
            ]));
        } else {
            out.push(plan.grid_row(self, None, lead, None, false));
            for (i, row) in self.rows.iter().enumerate() {
                out.push(plan.grid_row(self, Some(row), lead, Some(accent), i == self.selected));
            }
        }
        if self.section_len() > 0 {
            let word = match (self.lang, plan.short) {
                (Lang::En, false) => "Subagents",
                (Lang::En, true) => "SUB",
                (Lang::Zh, _) => "子代理",
            };
            out.push(Line::from(vec![
                Span::raw(pad.to_string()),
                Span::styled(rule(word, plan.block()), Style::new().fg(fixed::MUTED)),
            ]));
            let base = self.rows.len();
            for (i, row) in self.subs.iter().enumerate() {
                out.push(plan.grid_row(
                    self,
                    Some(row),
                    lead,
                    Some(accent),
                    base + i == self.selected,
                ));
            }
        }
        out
    }

    pub(super) fn render(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>> {
        let width = usize::from(width).max(1);
        if !self.loaded {
            let word = match self.lang {
                Lang::En => "Reading…",
                Lang::Zh => "正在读取…",
            };
            return vec![muted(word)];
        }
        let plan = Plan::pick(self, width);
        let placed = render::block(self.align, width, plan.block());
        let pad = " ".repeat(placed.lead);
        let mut out: Vec<Line<'static>> = self
            .summary(&plan, placed.width)
            .into_iter()
            .map(|text| Line::from(format!("{pad}{text}")))
            .collect();
        out.push(Line::default());
        let body = self.body(&plan, &pad, accent);
        let room = usize::from(rows).saturating_sub(out.len());
        let start = window_start(body.len(), room, self.line_of(self.selected));
        out.extend(body.into_iter().skip(start).take(room));
        out
    }
}
