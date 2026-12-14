// Startup config queries and every frame answer the input zone reads for itself.

use std::time::Duration;

use serde_json::{Value, json};

use super::ctx::{Context, Currency};
use super::notice::Notice;
use super::zone::InputZone;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::zone::main::val::Val;
use crate::ui::tui::zone::{Frame, Shout, name};

const GIT_SCAN_KEY: &str = "config.ui.tui.zone.main.input.deco.gitScanInterval";
const AUTO_PREPARE_KEY: &str = "config.ui.tui.zone.main.input.autoPrepare";
const FX_CURRENCY_KEY: &str = "config.ui.tui.fx.currency";
pub(super) const DEFAULT_MODEL_KEY: &str = "config.server.api.defaultModel";
const HOME_KEY: &str = "config.server.platform.home";
const LANG_KEY: &str = Lang::KEY;

impl InputZone {
    // First frame: the process-wide facts a draft can ask for on its own.
    pub fn boot(&mut self) {
        if self.booted {
            return;
        }
        self.booted = true;
        for key in [
            GIT_SCAN_KEY,
            AUTO_PREPARE_KEY,
            FX_CURRENCY_KEY,
            DEFAULT_MODEL_KEY,
            LANG_KEY,
            HOME_KEY,
        ] {
            self.want(key);
        }
    }

    pub(super) fn read_frame(&mut self, frame: &Frame) {
        let p = &frame.payload;
        match (frame.kind.as_str(), frame.name.as_str()) {
            ("call", "init") => {
                if let Some(effort) = p.opt_str("effort") {
                    self.data.effort = effort.to_ascii_lowercase();
                }
            }
            ("call", "meta") => self.read_meta(p),
            ("call", "config") => self.read_config(p),
            ("call", "usage") => self.read_usage(p),
            ("post", "meta") if p.get("error").is_some() => self.say_refused(p),
            ("post", "mailbox") if p.get("error").is_some() => self.mail_refused(p),
            ("local", "cwd") => {
                if let Some(path) = p.get("error").and_then(|e| e.opt_str("path")) {
                    self.say(&Notice::NoDir(path.to_string()));
                }
            }
            ("local", "refused") => self.refused(p),
            ("post", "default_model") => self.receipt("default_model", p),
            ("subscribe", "compact") => self.receipt("compact", p),
            ("subscribe", "submit") => {
                if p.get("error").is_some() {
                    self.refused(p);
                } else {
                    self.in_flight = None;
                }
            }
            ("local", "focus") => {
                self.focused = p.get("gained").and_then(Value::as_bool).unwrap_or(true);
            }
            _ => {}
        }
    }

    fn load_model(&mut self, address: &str) {
        self.data.address = Some(address.to_string());
        self.data.model = None;
        self.data.limit = 0;
        self.data.efforts.clear();
        self.want(&format!("models.model.{address}"));
    }

    fn read_meta(&mut self, row: &Value) {
        if let Some(name) = row.get("name") {
            self.data.name = name.as_str().map(str::to_string);
        }
        if let Some(cwd) = row.opt_str("cwd") {
            self.data.cwd.clear();
            self.data.cwd.push_str(cwd);
        }
        let (Some(provider), Some(model)) = (row.opt_str("provider"), row.opt_str("model")) else {
            return;
        };
        let address = format!("{provider}:{model}");
        if self.data.address.as_deref() != Some(address.as_str()) {
            self.load_model(&address);
        }
    }

    pub(super) fn model(&mut self, address: &str) {
        if self.data.address.is_some() {
            self.data.effort = "auto".to_string();
        }
        self.load_model(address);
    }

    fn read_config(&mut self, content: &Value) {
        let Some(key) = content.opt_str("key") else {
            return;
        };
        let value = content.get("value");
        match key {
            DEFAULT_MODEL_KEY => {
                if self.data.address.is_none()
                    && let Some(address) = value.and_then(Value::as_str).filter(|s| !s.is_empty())
                {
                    self.model(address);
                }
            }
            FX_CURRENCY_KEY => {
                if let Some(name) = value.and_then(Value::as_str)
                    && let Some(currency) = Currency::parse(name)
                {
                    self.data.money.currency = currency;
                    self.shouts
                        .push(Shout::new(name::CURRENCY, json!({"currency": name})));
                }
            }
            LANG_KEY => {
                if let Some(name) = value.and_then(Value::as_str)
                    && let Some(lang) = Lang::parse(name)
                {
                    self.data.lang = lang;
                    self.shouts
                        .push(Shout::new(name::LANG, json!({"lang": name})));
                }
            }
            GIT_SCAN_KEY => {
                if let Some(seconds) = value.and_then(Value::as_u64) {
                    self.data.git_scan = Some(Duration::from_secs(seconds.max(1)));
                }
            }
            AUTO_PREPARE_KEY => {
                self.data.auto_prepare = value.and_then(Value::as_bool).unwrap_or(false);
            }
            HOME_KEY => {
                if let Some(home) = value.and_then(Value::as_str) {
                    self.data.home = home.to_string();
                    self.shouts
                        .push(Shout::new(name::HOME, json!({"path": home})));
                }
            }
            _ => {
                if let Some(address) = key.strip_prefix("models.model.") {
                    self.read_model(address, value);
                    if let Some(entry) = value {
                        let mut body = entry.clone();
                        if let Some(map) = body.as_object_mut() {
                            map.insert("address".to_string(), json!(address));
                        }
                        self.shouts.push(Shout::new(name::MODEL_ENTRY, body));
                    }
                }
            }
        }
    }

    fn read_model(&mut self, address: &str, value: Option<&Value>) {
        if self.data.address.as_deref() != Some(address) {
            return;
        }
        let Some(entry) = value else {
            return;
        };
        self.data.model = entry.opt_str("name").map(str::to_string);
        self.data.provider = entry.opt_str("provider").map(str::to_string);
        self.data.limit = entry.u64("contextWindow").unwrap_or(0);
        self.data.efforts = entry
            .arr("reasoningEfforts")
            .iter()
            .filter_map(Value::as_str)
            .map(|r| r.trim().to_ascii_lowercase())
            .filter(|r| r != "auto")
            .collect();
    }

    fn read_usage(&mut self, content: &Value) {
        self.data.money.cny = content.f64("cny").unwrap_or(0.0);
        self.data.money.usd = content.f64("usd").unwrap_or(0.0);
        self.data.money.sub = content
            .get("subagent_price")
            .filter(|p| !p.is_null())
            .map(|price| match self.data.money.currency {
                Currency::Cny => price.f64("cny").unwrap_or(0.0),
                Currency::Usd => price.f64("usd").unwrap_or(0.0),
            })
            .filter(|sub| *sub > 0.0);
        self.data.context = Context {
            tokens: content.u64("context"),
            estimated: content.bool("estimated"),
        };
        self.data.baseline = content.u64("baseline_prompt");
    }
}
