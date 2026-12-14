// One request's message list: the system prompt first, then the rebuilt history, and an optional trailing user instruction.

use std::sync::Arc;

use super::message::{Message, WireMessage};
use super::protocol::ProtocolRequest;
use super::transcript;
use crate::server::config::Effort;

pub fn build(
    model: &str,
    max_output_tokens: u32,
    stream: bool,
    system: &str,
    stored: &[Message],
    tail: Option<&str>,
    tools_json: Arc<serde_json::Value>,
    effort: Effort,
) -> ProtocolRequest {
    let mut messages = Vec::with_capacity(stored.len() + 1 + usize::from(tail.is_some()));
    if !system.trim().is_empty() {
        messages.push(WireMessage::System {
            content: system.to_string(),
        });
    }
    messages.extend(transcript::to_wire(stored));
    if let Some(instruction) = tail {
        messages.push(WireMessage::User {
            content: instruction.to_string(),
        });
    }
    ProtocolRequest {
        model: model.to_string(),
        max_output_tokens,
        stream,
        messages,
        tools_json,
        effort,
    }
}
