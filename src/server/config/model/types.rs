// The `models.` types: what one provider entry and one model entry carry.

use std::sync::Arc;

use super::effort::Effort;
use super::header::Header;
use super::protocol::ProtocolId;
use super::sampling::Sampling;

#[derive(Debug, Clone)]
pub struct ModelsConfig {
    pub providers: Vec<Provider>,
}

#[derive(Debug, Clone)]
pub struct Provider {
    pub name: String,
    pub base_url: String,
    pub protocol: ProtocolId,
    pub api_key: String,
    // False sends no credential header at all.
    pub auth_header: bool,
    // Extra request lines, in the order they were written; a value may be a reserved word.
    pub custom_headers: Vec<Header>,
    // Statuses that retry on top of the built-in `429`.
    pub retry_statuses: Vec<u16>,
    pub models: Arc<[ModelEntry]>,
}

#[derive(Debug, Clone)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    pub context_window: u64,
    pub max_output_tokens: u64,
    // The model accepts image parts on the wire.
    pub vision: bool,
    // Whether the `task` tool may offer this model to a child.
    pub subagent: bool,
    // The thinking-effort rungs this model takes; empty takes none.
    pub efforts: Vec<Effort>,
    pub currency: Currency,
    pub cost: Cost,
    pub multiply: Vec<MultiplyRule>,
    pub auto_compact: Option<u64>,
    pub sampling: Sampling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Currency {
    #[default]
    CNY,
    USD,
}

impl Currency {
    pub fn as_str(self) -> &'static str {
        match self {
            Currency::CNY => "CNY",
            Currency::USD => "USD",
        }
    }

    pub(super) fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cny" | "rmb" => Some(Currency::CNY),
            "usd" => Some(Currency::USD),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Cost {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeWindow {
    pub start_min: u16,
    pub end_min: u16,
}

impl TimeWindow {
    // Parse `HH:MM-HH:MM` in the process's configured local zone; supports `24:00` as end and overnight spans like `22:00-02:00`.
    pub(super) fn parse(raw: &str) -> Option<Self> {
        let (start, end) = raw.split_once('-')?;
        let parse_min = |part: &str, allow_24: bool| -> Option<u16> {
            let (h, m) = part.trim().split_once(':')?;
            let h: u16 = h.trim().parse().ok()?;
            let m: u16 = m.trim().parse().ok()?;
            if h < 24 && m < 60 {
                Some(h * 60 + m)
            } else if allow_24 && h == 24 && m == 0 {
                Some(1440)
            } else {
                None
            }
        };
        let start_min = parse_min(start, false)?;
        let end_min = parse_min(end, true)?;
        (start_min != end_min).then_some(Self { start_min, end_min })
    }

    pub fn contains(self, minute: u16) -> bool {
        if self.start_min < self.end_min {
            minute >= self.start_min && minute < self.end_min
        } else {
            minute >= self.start_min || minute < self.end_min
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MultiplyRule {
    pub rate: f64,
    pub window: Option<TimeWindow>,
    pub context_above: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct ResolvedModel {
    pub provider_name: String,
    pub entry: ModelEntry,
}

impl ModelEntry {
    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    // Combined billing multiplier: highest rate per dimension (time window, context threshold), multiplied across dimensions.
    pub fn multiplier_at(&self, context_tokens: u64, stamp: Option<&str>) -> f64 {
        if self.multiply.is_empty() {
            return 1.0;
        }
        let minute = stamp
            .and_then(crate::platform::time::parse_stamp)
            .map(|secs| (secs.rem_euclid(86_400) / 60) as u16);
        let mut peak_rate: f64 = 1.0;
        let mut ctx_rate: f64 = 1.0;
        for rule in &self.multiply {
            if let (Some(window), Some(min)) = (rule.window, minute)
                && window.contains(min)
            {
                peak_rate = peak_rate.max(rule.rate);
            }
            if let Some(above) = rule.context_above
                && context_tokens > above
            {
                ctx_rate = ctx_rate.max(rule.rate);
            }
        }
        peak_rate * ctx_rate
    }

    pub fn is_multiplied(&self, context_tokens: u64, stamp: Option<&str>) -> bool {
        self.multiplier_at(context_tokens, stamp) > 1.0
    }
}
