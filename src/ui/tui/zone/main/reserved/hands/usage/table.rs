// The usage table: which columns this width holds, how wide each one is, and how a row is drawn.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::ui::tui::lang::Lang;
use crate::ui::tui::text::display_width;
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::main::input::Currency;
use crate::ui::tui::zone::main::num;
use crate::ui::tui::zone::main::reserved::hand::window_start;

use super::super::render::{self, Grid, left};
use super::intake::{Row, UsagePanel};

// Cells between two columns.
const GAP: usize = 2;

// The rule the subagents' section opens with, above its rows.
const SECTION_FIXED: usize = 1;

// Numeric columns after the label: total, input, output, cache read, cache write.
const COLS: usize = 5;

// The header words of one face.
fn headers(lang: Lang, short: bool) -> [&'static str; COLS] {
    match (lang, short) {
        (Lang::En, false) => ["Total", "Input", "Output", "CacheRead", "CacheWrite"],
        (Lang::En, true) => ["To", "In", "Ou", "CR", "CW"],
        (Lang::Zh, _) => ["合计", "输入", "输出", "缓存读", "缓存写"],
    }
}

// The label column's header.
fn label_head(lang: Lang, short: bool) -> &'static str {
    match (lang, short) {
        (Lang::En, true) => "Mo",
        (Lang::En, false) => "Model",
        (Lang::Zh, _) => "模型",
    }
}

// One cell's text, before padding. Column 0 is money: it is never shortened, so it claims whatever
// the widest drawn amount needs.
fn cell(panel: &UsagePanel, row: &Row, col: usize, percent: bool) -> String {
    if col == 0 {
        let symbol = panel.currency.symbol();
        return match row.priced {
            true => num::money(panel.total_of(row), symbol),
            false => "—".to_string(),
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
    let denom = row.total();
    let share = match denom {
        0 => 0.0,
        denom => part as f64 / denom as f64 * 100.0,
    };
    format!("{share:.1}%")
}

// Each column's natural width: the widest of its head and the cells of every drawn row.
fn numeric(panel: &UsagePanel, percent: bool, heads: [&'static str; COLS]) -> [usize; COLS] {
    let mut out = heads.map(display_width);
    for row in panel.drawn() {
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = (*slot).max(display_width(&cell(panel, row, i, percent)));
        }
    }
    out
}

// The address face's label width, over every drawn row.
fn addr_width(panel: &UsagePanel) -> usize {
    panel
        .drawn()
        .map(|row| display_width(&row.address))
        .fold(display_width(label_head(panel.lang, false)), usize::max)
}

// The display-name face's label width, over every drawn row.
fn named_width(panel: &UsagePanel) -> usize {
    panel
        .drawn()
        .map(|row| display_width(&row.named()))
        .fold(display_width(label_head(panel.lang, false)), usize::max)
}

// The column plan for one width.
#[derive(Debug, Clone)]
struct Plan {
    label: usize,
    // Numeric widths by column; `None` = the column is dropped.
    widths: [Option<usize>; COLS],
    headers: [&'static str; COLS],
    // Headers and summary words are abbreviated.
    short: bool,
    // The label shows the display name instead of the address.
    named: bool,
    // The token columns show percentages.
    percent: bool,
}

impl Plan {
    // Every cell the block takes, gaps included.
    fn block(&self) -> usize {
        let mut out = self.label;
        let mut cols = 0;
        for width in self.widths.iter().flatten() {
            out += width;
            cols += 1;
        }
        out + GAP * cols
    }

    // Pick the face and the columns this width holds, widest first.
    fn pick(panel: &UsagePanel, width: usize) -> Plan {
        let width = width.max(1);
        let full = headers(panel.lang, false);
        let short = headers(panel.lang, true);
        let all = [true; COLS];
        // Room: the address, exact counts, full heads.
        let room = numeric(panel, panel.brief, full);
        if let Some(label) = Self::fitted(addr_width(panel), &room, all, width) {
            return Plan {
                label,
                widths: room.map(Some),
                headers: full,
                short: false,
                named: false,
                percent: panel.brief,
            };
        }
        // Fixed narrowing: display names, percentages, full heads.
        let pct = numeric(panel, true, full);
        if let Some(label) = Self::fitted(named_width(panel), &pct, all, width) {
            return Plan {
                label,
                widths: pct.map(Some),
                headers: full,
                short: false,
                named: true,
                percent: true,
            };
        }
        // English heads and summary words shorten together.
        if panel.lang == Lang::En {
            let cut = numeric(panel, true, short);
            if let Some(label) = Self::fitted(named_width(panel), &cut, all, width) {
                return Plan {
                    label,
                    widths: cut.map(Some),
                    headers: short,
                    short: true,
                    named: true,
                    percent: true,
                };
            }
        }
        // Columns leave: cache write, cache read, output, input.
        let (headers, widths, abbrev) = match panel.lang {
            Lang::En => (short, numeric(panel, true, short), true),
            Lang::Zh => (full, pct, false),
        };
        let mut keep = [true; COLS];
        for col in [4, 3, 2, 1] {
            keep[col] = false;
            if let Some(label) = Self::fitted(named_width(panel), &widths, keep, width) {
                return Plan {
                    label,
                    widths: std::array::from_fn(|i| keep[i].then(|| widths[i])),
                    headers,
                    short: abbrev,
                    named: true,
                    percent: true,
                };
            }
        }
        Self::floor(panel, &widths, headers, abbrev, width)
    }

    // The plan when the column set keeps the label's natural width.
    fn fitted(
        natural: usize,
        widths: &[usize; COLS],
        keep: [bool; COLS],
        width: usize,
    ) -> Option<usize> {
        let mut sum = 0;
        let mut cols = 0;
        for (i, width) in widths.iter().enumerate() {
            if keep[i] {
                sum += *width;
                cols += 1;
            }
        }
        (sum + GAP * cols + natural <= width).then_some(natural)
    }

    // The narrowest plan that still draws: the total column whole, a clipped label.
    fn floor(
        panel: &UsagePanel,
        widths: &[usize; COLS],
        headers: [&'static str; COLS],
        short: bool,
        width: usize,
    ) -> Plan {
        let mut keep = [false; COLS];
        keep[0] = true;
        let rest = width.saturating_sub(widths[0] + GAP).max(1);
        Plan {
            label: named_width(panel).min(rest),
            widths: std::array::from_fn(|i| keep[i].then(|| widths[i])),
            headers,
            short,
            named: true,
            percent: true,
        }
    }

    // The numeric columns: width and cell, in the plan's own order.
    fn columns(&self, panel: &UsagePanel, row: Option<&Row>) -> (Vec<usize>, Vec<String>) {
        let mut widths = Vec::new();
        let mut cells = Vec::new();
        for (i, width) in self.widths.iter().enumerate() {
            let Some(width) = width else {
                continue;
            };
            widths.push(*width);
            cells.push(match row {
                Some(row) => cell(panel, row, i, self.percent),
                None => self.headers[i].to_string(),
            });
        }
        (widths, cells)
    }

    // The head row.
    fn head(&self, panel: &UsagePanel, pad: &str) -> Line<'static> {
        let (mut widths, mut cells) = self.columns(panel, None);
        widths.insert(0, self.label);
        cells.insert(0, label_head(panel.lang, self.short).to_string());
        let mut right = left(&widths);
        for flag in right.iter_mut().skip(1) {
            *flag = true;
        }
        Grid {
            widths: &widths,
            right: &right,
            gap: GAP,
            lead: pad.len(),
        }
        .head(&cells)
    }

    // One model row, accented while the cursor sits on it.
    fn model_line(
        &self,
        panel: &UsagePanel,
        row: &Row,
        pad: &str,
        accent: &Accent,
        selected: bool,
    ) -> Line<'static> {
        let (mut widths, mut cells) = self.columns(panel, Some(row));
        let label = match self.named {
            true => row.named(),
            false => row.address.clone(),
        };
        widths.insert(0, self.label);
        cells.insert(0, label);
        let mut right = left(&widths);
        for flag in right.iter_mut().skip(1) {
            *flag = true;
        }
        Grid {
            widths: &widths,
            right: &right,
            gap: GAP,
            lead: pad.len(),
        }
        .row(&cells, selected, accent)
    }
}

// The section rule: `+- - - - word - - - -+`, exactly the table block's width; a block too narrow for
// the frame leaves the bare word.
fn rule(word: &str, block: usize) -> String {
    let word_w = display_width(word);
    if block < word_w + 6 {
        return word.to_string();
    }
    let inner = block - 2;
    let lead = ((inner - word_w) / 2) & !1;
    let tail = inner - word_w - lead;
    format!("+{}{word}{}+", dash(lead), gap(tail))
}

// `-` and spaces, a dash first and a space last.
fn dash(n: usize) -> String {
    (0..n).map(|i| if i % 2 == 0 { '-' } else { ' ' }).collect()
}

// `-` and spaces, a space first and a dash last.
fn gap(n: usize) -> String {
    (0..n).map(|i| if i % 2 == 0 { ' ' } else { '-' }).collect()
}

impl UsagePanel {
    // The row's total in the panel's currency.
    fn total_of(&self, row: &Row) -> f64 {
        match self.currency {
            Currency::Cny => row.total_cny,
            Currency::Usd => row.total_usd,
        }
    }

    // Every row the body draws: the main table's, then the subagents' when their section is drawn.
    fn drawn(&self) -> impl Iterator<Item = &Row> {
        let subs: &[Row] = match self.section_len() {
            0 => &[],
            _ => &self.subs,
        };
        self.rows.iter().chain(subs.iter())
    }

    // The rows the subagents' section takes: nothing when the pool holds no bill.
    pub(super) fn section_len(&self) -> usize {
        match self.subs.iter().any(|row| row.total() > 0) {
            true => SECTION_FIXED + self.subs.len(),
            false => 0,
        }
    }

    // The rows the cursor walks: the main table's, then the subagents'.
    pub(super) fn picks(&self) -> usize {
        match self.section_len() {
            0 => self.rows.len(),
            _ => self.rows.len() + self.subs.len(),
        }
    }

    // The body line a pick sits on: the head, the main rows, then the section.
    fn line_of(&self, pick: usize) -> usize {
        let main = self.rows.len();
        if pick < main {
            return 1 + pick;
        }
        1 + main + SECTION_FIXED + (pick - main)
    }

    // The two rows above the table.
    fn summary(&self, plan: &Plan, avail: usize) -> Vec<String> {
        let prompt: u64 = self.rows.iter().map(|row| row.prompt).sum();
        let completion: u64 = self.rows.iter().map(|row| row.completion).sum();
        let cached: u64 = self.rows.iter().map(|row| row.cached).sum();
        let rounds: u64 = self.rows.iter().map(|row| row.rounds).sum();
        let total = prompt + completion;
        let hit = match total {
            0 => 0.0,
            total => cached as f64 / total as f64 * 100.0,
        };
        let (token_word, hit_word) = match (self.lang, plan.short) {
            (Lang::En, false) => ("Total Token", "Cache Hit Rate"),
            (Lang::En, true) => ("TT", "CHR"),
            (Lang::Zh, _) => ("总词元", "缓存命中率"),
        };
        let figure = match plan.named {
            true => num::compact(total, self.lang),
            false => num::exact(total, self.lang),
        };
        let counted = match (self.lang, plan.short) {
            (Lang::En, false) => format!("{rounds} rounds"),
            (Lang::En, true) => format!("{rounds} Rds"),
            (Lang::Zh, _) => format!("{rounds} 轮"),
        };
        let long = format!("{hit_word}: {hit:.2}%   {counted}");
        let short = format!("{hit_word}: {hit:.2}%");
        let second = match display_width(&long) <= avail {
            true => long,
            false => short,
        };
        vec![
            render::clip(&format!("{token_word}: {figure}"), avail),
            render::clip(&second, avail),
        ]
    }

    // The body: the head, the main rows, then the subagents' section. Both tables share one window,
    // so the cursor walks out of either into the other.
    fn body(&self, plan: &Plan, pad: &str, accent: &Accent) -> Vec<Line<'static>> {
        let mut out: Vec<Line<'static>> = Vec::new();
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
            out.push(plan.head(self, pad));
            for (i, row) in self.rows.iter().enumerate() {
                out.push(plan.model_line(self, row, pad, accent, i == self.selected));
            }
        }
        section(self, plan, pad, accent, &mut out);
        out
    }

    // The whole strip: the summary, the blank, then the body, windowed to the rows given.
    pub(super) fn render(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>> {
        let width = usize::from(width).max(1);
        if !self.loaded {
            let word = match self.lang {
                Lang::En => "Reading…",
                Lang::Zh => "正在读取…",
            };
            return vec![Line::from(Span::styled(
                word,
                Style::new().fg(fixed::MUTED),
            ))];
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

// Draw the subagents' section into `out`; nothing when the pool holds no bill.
fn section(
    panel: &UsagePanel,
    plan: &Plan,
    pad: &str,
    accent: &Accent,
    out: &mut Vec<Line<'static>>,
) {
    if panel.section_len() == 0 {
        return;
    }
    let word = match (panel.lang, plan.short) {
        (Lang::En, false) => "Subagents",
        (Lang::En, true) => "SUB",
        (Lang::Zh, _) => "子代理",
    };
    out.push(Line::from(vec![
        Span::raw(pad.to_string()),
        Span::styled(rule(word, plan.block()), Style::new().fg(fixed::MUTED)),
    ]));
    let base = panel.rows.len();
    for (i, row) in panel.subs.iter().enumerate() {
        out.push(plan.model_line(panel, row, pad, accent, base + i == panel.selected));
    }
}
