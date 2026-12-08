// Raw usage answers decoded into one row per model, and the panel's own state.

use std::collections::BTreeMap;

use ratatui::text::Line;
use serde_json::Value;

use crate::ui::tui::action::Key;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::main::desk::Reply;
use crate::ui::tui::zone::main::input::Currency;
use crate::ui::tui::zone::main::reserved::hand::{Hand, Report};

use super::super::render::Align;
use super::keys;

// The config key that places the panel's block.
pub const ALIGN_KEY: &str = "config.ui.tui.zone.main.reserved.usageAlign";

// One model's share of the bill.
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
    // The model carries a price entry.
    pub(super) priced: bool,
    pub(super) total_cny: f64,
    pub(super) total_usd: f64,
}

impl Row {
    // Tokens billed on this model, cache reads included in the prompt.
    pub(super) fn total(&self) -> u64 {
        self.prompt + self.completion
    }

    // Input tokens no cache reported: the four columns are one partition of the total.
    pub(super) fn input(&self) -> u64 {
        self.prompt
            .saturating_sub(self.cached)
            .saturating_sub(self.written)
    }

    // The narrowed label: the display name over the provider.
    pub(super) fn named(&self) -> String {
        match (&self.display, &self.provider) {
            (Some(display), Some(provider)) if !provider.is_empty() => {
                format!("{display}({provider})")
            }
            (Some(display), _) => display.clone(),
            _ => self.address.clone(),
        }
    }

    // One `groups` row, decoded.
    pub(super) fn of(group: &Value) -> Row {
        let price = group.get("price").filter(|value| !value.is_null());
        let money = |key: &str| price.and_then(|p| p.get(key)).and_then(Value::as_f64);
        let number = |key: &str| group.get(key).and_then(Value::as_u64).unwrap_or(0);
        Row {
            address: group
                .get("address")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            display: None,
            provider: None,
            rounds: number("rounds"),
            prompt: number("prompt_tokens"),
            completion: number("completion_tokens"),
            cached: number("cached_tokens"),
            written: number("cache_write_tokens"),
            priced: price.is_some(),
            total_cny: money("cny").unwrap_or(0.0),
            total_usd: money("usd").unwrap_or(0.0),
        }
    }
}

// The panel's state.
#[derive(Debug, Default)]
pub struct UsagePanel {
    // The selected table row.
    pub(super) selected: usize,
    pub(super) open: bool,
    // The numbers arrived at least once.
    pub(super) loaded: bool,
    pub(super) rows: Vec<Row>,
    // The subagents' pool, one row per model, decoded from the same answer.
    pub(super) subs: Vec<Row>,
    pub(super) lang: Lang,
    pub(super) currency: Currency,
    pub(super) align: Align,
    // `true` = the per-model share face; `false` = exact token counts.
    pub(super) brief: bool,
    // Display names by address, from the model entries the session answered.
    pub(super) displays: BTreeMap<String, (String, String)>,
}

impl UsagePanel {
    // The view's usage arrived: keep the rows and ask for the display names still missing.
    pub fn take(&mut self, answer: &Value) -> Vec<String> {
        let Some(groups) = answer.get("groups").and_then(Value::as_array) else {
            return Vec::new();
        };
        self.rows = groups.iter().map(Row::of).collect();
        self.subs = answer
            .get("subagent_groups")
            .and_then(Value::as_array)
            .map(|groups| groups.iter().map(Row::of).collect())
            .unwrap_or_default();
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

    // A different session drops the rows, the load flag and the selection; the process-wide facts stay.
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

    // One model entry landed: its display name joins the pool.
    pub fn display(&mut self, entry: &Value) {
        let Some(address) = entry.get("address").and_then(Value::as_str) else {
            return;
        };
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            return;
        };
        let provider = entry
            .get("provider")
            .and_then(Value::as_str)
            .unwrap_or_default();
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

    pub(super) fn close(&mut self) {
        self.open = false;
    }

    // The two summary rows, the blank, and the body. The desk caps the height.
    fn height(&self) -> usize {
        if !self.loaded {
            return 1;
        }
        3 + 1 + self.rows.len() + self.section_len()
    }
}

impl Hand for UsagePanel {
    // Open right away: the numbers arrive on their own, a frame or two later.
    fn arrived(&mut self) {
        self.open = true;
    }

    fn report(&self) -> Report {
        Report {
            rows: self.height() as u16,
            keys: keys::PANEL_KEYS,
        }
    }

    // Nothing to report until the numbers arrived.
    fn ready(&self) -> bool {
        self.loaded
    }

    fn stays(&self) -> bool {
        self.open
    }

    fn on_key(&mut self, key: &Key) -> Option<Reply> {
        self.react(key)
    }

    fn draw(&self, width: u16, rows: u16, accent: &Accent) -> Vec<Line<'static>> {
        self.render(width, rows, accent)
    }

    fn left(&mut self) {
        self.close();
    }
}
