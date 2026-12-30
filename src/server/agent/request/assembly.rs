// One request's message list: the system prompt first, then the rebuilt history, and an optional trailing user instruction.

use std::borrow::Cow;

use super::protocol::ProtocolRequest;
use super::transcript;
use crate::server::agent::contract::message::{Message, WireMessage};
use crate::server::config::{Effort, Sampling};

pub fn build<'a>(
    model: &'a str,
    max_output_tokens: u32,
    stream: bool,
    system: &'a str,
    stored: &'a [Message],
    tail: Option<&'a str>,
    tools_json: &'a serde_json::Value,
    effort: Effort,
    sampling: Sampling,
) -> ProtocolRequest<'a> {
    let mut messages = Vec::with_capacity(stored.len() + 1 + usize::from(tail.is_some()));
    if !system.trim().is_empty() {
        messages.push(WireMessage::System { content: system });
    }
    messages.extend(transcript::to_wire(stored));
    if let Some(instruction) = tail {
        messages.push(WireMessage::User {
            content: Cow::Borrowed(instruction),
        });
    }
    ProtocolRequest {
        model,
        max_output_tokens,
        stream,
        messages,
        tools_json,
        effort,
        sampling,
    }
}
