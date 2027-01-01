// The figures the statusline and the editor read: one row, owned by the id this zone follows.

use std::time::Duration;

use super::super::num;
use crate::ui::tui::lang::Lang;

// The currency the cost pill counts in; the config answers, CNY until it does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Currency {
    #[default]
    Cny,
    Usd,
}

impl Currency {
    // The config's spelling, CNY or USD; anything else leaves the choice alone.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "cny" | "rmb" => Some(Self::Cny),
            "usd" => Some(Self::Usd),
            _ => None,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Cny => "¥",
            Self::Usd => "$",
        }
    }
}

// What the session has cost, both sides of the rate; the display picks one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Money {
    pub cny: f64,
    pub usd: f64,
    // The subagents' pool in the display currency; `None` = no price known or all zero.
    pub sub: Option<f64>,
    pub currency: Currency,
    pub multiplied: bool,
}

impl Money {
    // The pill's text: `¥1.23(+0.45)` while the subagents' pool carries a price, `¥1.23` alone when it does not; `¥0.00` until the first price is known.
    pub fn text(&self) -> String {
        let total = match self.currency {
            Currency::Cny => self.cny,
            Currency::Usd => self.usd,
        };
        let mut out = if self.multiplied {
            format!("！{}", num::money(total, self.currency.symbol()))
        } else {
            num::money(total, self.currency.symbol())
        };
        if let Some(sub) = self.sub.filter(|sub| *sub > 0.0) {
            out.push_str(&format!("(+{})", num::money(sub, "")));
        }
        out
    }
}

// The context the next request would carry, and whether that number is an estimate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Context {
    pub tokens: Option<u64>,
    pub estimated: bool,
}

// Everything the editor, the statusline and the desk's hands read of one id.
#[derive(Debug, Clone, Default)]
pub struct Data {
    // The model's display name; `None` while the config has not answered.
    pub model: Option<String>,

    // The model's provider, once the config entry has answered.
    pub provider: Option<String>,

    // The display language, from `config.ui.lang`.
    pub lang: Lang,

    // The model's address, `<provider>:<model>`.
    pub address: Option<String>,

    // How hard this id asks the model to think; memory-only, `Auto` by default.
    pub effort: String,

    // The rungs the model declares; empty means it takes no effort.
    pub efforts: Vec<String>,

    // The conversation's name; a draft shows its directory instead.
    pub name: Option<String>,

    // Where the conversation runs.
    pub cwd: String,

    // The directory moved for one tool call only.
    pub temporary: bool,

    // The prompt a draft will run with, chosen before its first message.
    pub profile: Option<String>,

    // Whether the user picked the draft's directory; an unpicked one lets the server fall back.
    pub picked: bool,

    // Where the context stands; the model's window is `limit`.
    pub context: Context,

    // The archive's smallest measured context: what to show before a request lands.
    pub baseline: Option<u64>,

    // The model's context window.
    pub limit: u64,

    // Prompt token threshold for automatic compaction, when declared on the model.
    pub auto_compact: Option<u64>,

    // What this id has cost so far.
    pub money: Money,

    // Seconds between git scans of the workspace; `None` until the config answers.
    pub git_scan: Option<Duration>,

    // What `~` stands for; the process's, so a row change keeps it.
    pub home: String,

    // A round is running.
    pub busy: bool,
}

impl Data {
    // Whether the model this id shows declares a thinking effort of its own.
    pub fn takes_effort(&self) -> bool {
        !self.efforts.is_empty()
    }

    // The row a draft's opening message carries.
    pub fn opening(&self) -> crate::ui::tui::zone::Frame {
        use serde_json::json;
        let model = self
            .address
            .as_deref()
            .and_then(|address| address.split_once(':'))
            .map(|(provider, model)| json!({ "provider": provider, "model": model }));
        // An unset rung is `null`, not an empty string: the server rejects `""` as an unknown effort.
        let effort = (!self.effort.is_empty()).then(|| self.effort.clone());
        let content = json!({
            "cwd": self.cwd,
            "name": self.name,
            "model": model,
            "profile": self.profile,
            "effort": effort,
            "fallback": !self.picked,
        });
        crate::ui::tui::zone::Frame::new("post", "init", content)
    }

    // Wipe the row to a blank draft, keeping only the process-wide facts: the language, directory, scan interval, home and currency.
    pub fn turn(&mut self) {
        let lang = self.lang;
        let cwd = self.cwd.clone();
        let git_scan = self.git_scan;
        let home = self.home.clone();
        let currency = self.money.currency;
        *self = Data {
            lang,
            cwd,
            git_scan,
            home,
            money: Money {
                currency,
                ..Money::default()
            },
            ..Data::default()
        };
    }
}

// What one part is handed: the followed id's row.
pub struct Ctx<'a> {
    pub data: &'a Data,
}
