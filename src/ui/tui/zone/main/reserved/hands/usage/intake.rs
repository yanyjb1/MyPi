// Raw usage answers decoded into one row per model, and the panel's own state.

use std::collections::BTreeMap;

use ratatui::text::Line;
use serde_json::Value;

use super::super::render::Align;
use crate::ui::tui::action::{Key, KeyCode};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::Claim;
use crate::ui::tui::zone::main::desk::Reply;
use crate::ui::tui::zone::main::input::Currency;
use crate::ui::tui::zone::main::reserved::hand::{Hand, Report, key, step_clamp};
use crate::ui::tui::zone::main::val::Val;

pub const ALIGN_KEY: &str = "config.ui.tui.zone.main.reserved.usageAlign";

const PANEL_KEYS: &[Claim] = &[
    key(KeyCode::Esc),
    key(KeyCode::Up),
    key(KeyCode::Down),
    key(KeyCode::Tab),
];

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row {
    pub(super) address: String,
    pub(super) display: Option<String>,
    pub(super) provider: Option<String>,
    pub(super) rounds: u64,
    pub(super) prompt: u64,
    pub(super) completion: u64,
    pub(super) cached: u64,
    pub(super) written: u64,
    pub(super) priced: bool,
    pub(super) total_cny: f64,
    pub(super) total_usd: f64,
}

impl Row {
    pub(super) fn total(&self) -> u64 {
        self.prompt + self.completion
    }

    pub(super) fn input(&self) -> u64 {
        self.prompt
            .saturating_sub(self.cached)
            .saturating_sub(self.written)
    }

    pub(super) fn named(&self) -> String {
        match (&self.display, &self.provider) {
            (Some(display), Some(provider)) if !provider.is_empty() => {
                format!("{display}({provider})")
            }
            (Some(display), _) => display.clone(),
            _ => self.address.clone(),
        }
    }

    pub(super) fn of(group: &Value) -> Row {
        let price = group.get("price").filter(|v| !v.is_null());
        Row {
            address: group.str("address").to_string(),
            display: None,
            provider: None,
            rounds: group.u64("rounds").unwrap_or(0),
            prompt: group.u64("prompt_tokens").unwrap_or(0),
            completion: group.u64("completion_tokens").unwrap_or(0),
            cached: group.u64("cached_tokens").unwrap_or(0),
            written: group.u64("cache_write_tokens").unwrap_or(0),
            priced: price.is_some(),
            total_cny: price.and_then(|p| p.f64("cny")).unwrap_or(0.0),
            total_usd: price.and_then(|p| p.f64("usd")).unwrap_or(0.0),
        }
    }
}

#[derive(Debug, Default)]
pub struct UsagePanel {
    pub(super) selected: usize,
    pub(super) open: bool,
    pub(super) loaded: bool,
    pub(super) rows: Vec<Row>,
    pub(super) subs: Vec<Row>,
    pub(super) lang: Lang,
    pub(super) currency: Currency,
    pub(super) align: Align,
    pub(super) brief: bool,
    pub(super) displays: BTreeMap<String, (String, String)>,
}

impl UsagePanel {
    pub fn take(&mut self, answer: &Value) -> Vec<String> {
        let Some(groups) = answer.opt_arr("groups") else {
            return Vec::new();
        };
        self.rows = groups.iter().map(Row::of).collect();
        self.subs = answer.arr("subagent_groups").iter().map(Row::of).collect();
        for row in self.rows.iter_mut().chain(self.subs.iter_mut()) {
            if let Some((display, provider)) = self.displays.get(&row.address) {
                row.display = Some(display.clone());
                row.provider = Some(provider.clone());
            }
        }
        self.selected = self.selected.min(self.picks().saturating_sub(1));
        self.loaded = true;
        self.rows
            .iter()
            .chain(self.subs.iter())
            .filter(|row| !self.displays.contains_key(&row.address) && !row.address.is_empty())
            .map(|row| format!("models.model.{}", row.address))
            .collect()
    }

    pub fn reset(&mut self) {
        self.selected = 0;
        self.loaded = false;
        self.rows.clear();
        self.subs.clear();
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    pub fn set_currency(&mut self, currency: Currency) {
        self.currency = currency;
    }

    pub fn set_align(&mut self, align: Align) {
        self.align = align;
    }

    pub fn display(&mut self, entry: &Value) {
        let (Some(address), Some(name)) = (entry.opt_str("address"), entry.opt_str("name")) else {
            return;
        };
        let provider = entry.str("provider");
        self.displays.insert(
            address.to_string(),
            (name.to_string(), provider.to_string()),
        );
        for row in self.rows.iter_mut().chain(self.subs.iter_mut()) {
            if row.address == address {
                row.display = Some(name.to_string());
                row.provider = Some(provider.to_string());
            }
        }
    }

    fn height(&self) -> usize {
        if !self.loaded {
            return 1;
        }
        3 + 1 + self.rows.len() + self.section_len()
    }
}

impl Hand for UsagePanel {
    fn arrived(&mut self) {
        self.open = true;
    }

    fn report(&self) -> Report {
        Report {
            rows: self.height() as u16,
            keys: PANEL_KEYS,
        }
    }

    fn ready(&self) -> bool {
        self.loaded
    }

    fn stays(&self) -> bool {
        self.open
    }

    fn on_key(&mut self, key: &Key) -> Option<Reply> {
        match key.code {
            KeyCode::Esc => self.open = false,
            KeyCode::Up => self.selected = step_clamp(self.selected, -1, self.picks()),
            KeyCode::Down => self.selected = step_clamp(self.selected, 1, self.picks()),
            KeyCode::Tab => self.brief = !self.brief,
            _ => {}
        }
        None
    }

    fn draw(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>> {
        self.render(width, rows, accent)
    }

    fn left(&mut self) {
        self.open = false;
    }
}
