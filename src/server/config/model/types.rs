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
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    // The model accepts image parts on the wire.
    pub vision: bool,
    // Whether the `task` tool may offer this model to a child.
    pub subagent: bool,
    // The thinking-effort rungs this model takes; empty takes none.
    pub efforts: Vec<Effort>,
    pub currency: Currency,
    pub cost: Cost,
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
}
