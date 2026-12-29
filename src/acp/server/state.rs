// In-memory state for active ACP prompts and turn usage tracking.

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use serde_json::{Value, json};

#[derive(Debug, Clone, Default)]
pub struct TurnUsage {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_tokens: i64,
    pub cache_write_tokens: i64,
}

impl TurnUsage {
    pub fn record(&mut self, usage: &Value) {
        if usage.is_null() {
            return;
        }
        if let Some(v) = usage.get("prompt").and_then(Value::as_i64) {
            self.input_tokens += v;
        }
        if let Some(v) = usage.get("completion").and_then(Value::as_i64) {
            self.output_tokens += v;
        }
        if let Some(v) = usage.get("cached").and_then(Value::as_i64) {
            self.cached_tokens += v;
        }
        if let Some(v) = usage.get("cache_write").and_then(Value::as_i64) {
            self.cache_write_tokens += v;
        }
    }

    pub fn to_acp_value(&self) -> Option<Value> {
        if self.input_tokens == 0
            && self.output_tokens == 0
            && self.cached_tokens == 0
            && self.cache_write_tokens == 0
        {
            return None;
        }
        Some(json!({
            "inputTokens": self.input_tokens,
            "outputTokens": self.output_tokens,
            "cachedReadTokens": self.cached_tokens,
            "cachedWriteTokens": self.cache_write_tokens,
            "totalTokens": self.input_tokens + self.output_tokens,
        }))
    }
}

#[derive(Debug, Clone)]
pub struct PromptOutcome {
    pub stop_reason: String,
    pub usage: Option<Value>,
}

pub struct ActivePrompt {
    pub cancelled: bool,
    pub compaction_id: Option<String>,
    pub usage: TurnUsage,
    pub done_tx: Sender<PromptOutcome>,
}

#[derive(Default)]
pub struct ServerState {
    pub watched: Option<i64>,
    pub active: HashMap<i64, ActivePrompt>,
    pub next_compaction: u64,
}

impl ServerState {
    pub fn finish_all_disconnected(&mut self) {
        for (_, prompt) in self.active.drain() {
            let _ = prompt.done_tx.send(PromptOutcome {
                stop_reason: "cancelled".to_string(),
                usage: prompt.usage.to_acp_value(),
            });
        }
    }
}
