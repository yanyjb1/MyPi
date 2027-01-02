// The loop's own settings and one session's request side: the model it asks, and the prefix every lap leads with.

use std::sync::Arc;

use crate::server::agent::contract::types::Transport;
use crate::server::config::{Effort, Sampling};

// Values every turn in this loop runs with.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub max_tool_rounds: Option<usize>,
    pub scrooge: bool,
}

// What every lap of one session sends: the model, the system prompt, the manuals, the cut.
#[derive(Clone)]
pub struct Config {
    pub provider: String,
    pub model: String,
    pub system: String,
    // The manuals serialized once when the session was booked; a lap never rebuilds them.
    pub tools_json: Arc<serde_json::Value>,
    // How hard this session asks the model to think; never stored, never replayed.
    pub effort: Effort,
    // Effective sampling parameters; absent fields stay off the wire.
    pub sampling: Sampling,
    // Prompt token threshold for automatic compaction after a normal turn finishes.
    pub auto_compact: Option<u64>,
    // The compaction instruction template; `{{focus}}` marks where the focus goes.
    pub compact: String,
}

impl Config {
    pub(crate) fn new(birth: &super::book::Birth) -> Self {
        let tools_json =
            serde_json::to_value(birth.manuals.as_ref()).expect("tool manuals serialize to JSON");
        Self {
            provider: birth.provider.clone(),
            model: birth.model.clone(),
            system: birth.system.clone(),
            tools_json: Arc::new(tools_json),
            effort: birth.effort,
            sampling: birth.sampling,
            auto_compact: birth.auto_compact,
            compact: birth.compact.clone(),
        }
    }

    pub fn transport(&self) -> Transport {
        Transport::new(self.provider.clone(), self.model.clone())
    }
}
