// The protocol boundary: the endpoint, the request the caller fills, the bytes a call becomes, the trait, and the per-provider factory.

use std::io::BufRead;
use std::sync::Arc;

use anyhow::Result;

use crate::platform::stop::Stop;
use crate::server::config::{Effort, ProtocolId, Sampling};

use super::anthropic::messages::Messages as AnthropicMessages;
use super::google::gemini::Gemini as GoogleGemini;
use super::openai::completion::Completion;
use super::openai::deepseek::Deepseek;
use super::openai::response::Response as OpenaiResponse;
use crate::server::agent::contract::live::Stream;
use crate::server::agent::contract::message::{AssistantMessage, WireMessage};
use crate::server::agent::contract::types::Block;

// One protocol for one provider id.
pub(crate) fn build(id: ProtocolId) -> Box<dyn Protocol> {
    match id {
        ProtocolId::Completion => Box::new(Completion::new()),
        ProtocolId::Deepseek => Box::new(Deepseek::new()),
        ProtocolId::OpenaiResponse => Box::new(OpenaiResponse::new()),
        ProtocolId::AnthropicMessages => Box::new(AnthropicMessages::new()),
        ProtocolId::GoogleGemini => Box::new(GoogleGemini::new()),
    }
}

// What one protocol needs to know about its host.
#[derive(Debug, Clone)]
pub struct Endpoint {
    pub base_url: String,
    pub api_key: String,
    // False sends no credential header at all.
    pub auth_header: bool,
}

// Everything one call sends, borrowing history payloads until serialization writes the wire bytes.
#[derive(Debug, Clone)]
pub struct ProtocolRequest<'a> {
    pub model: &'a str,
    pub max_output_tokens: u32,
    pub stream: bool,
    pub messages: Vec<WireMessage<'a>>,
    // The session's manuals, already serialized by the one that owns them.
    pub tools_json: &'a serde_json::Value,
    // How hard to think; `Auto` leaves the field off the body.
    pub effort: Effort,
    // Optional sampling parameters; absent fields stay off the body.
    pub sampling: Sampling,
}

impl ProtocolRequest<'_> {
    // Pre-size the JSON buffer so large requests avoid doubling reallocations mid-write.
    pub fn estimated_body_bytes(&self) -> usize {
        let mut total = 256 + self.model.len();
        if self
            .tools_json
            .as_array()
            .is_some_and(|list| !list.is_empty())
        {
            total += 4096;
        }
        for message in &self.messages {
            total += 64;
            match message {
                WireMessage::System { content } => total += content.len(),
                WireMessage::User { content } => total += content.len(),
                WireMessage::Assistant {
                    content,
                    tool_calls,
                    reasoning,
                } => {
                    total += content.map_or(0, str::len);
                    total += reasoning.map_or(0, str::len);
                    for call in tool_calls {
                        total += 64 + call.id.len() + call.name.len() + call.arguments.len();
                    }
                }
                WireMessage::Tool {
                    tool_call_id,
                    content,
                    images,
                } => {
                    total += tool_call_id.len() + content.len();
                    for image in *images {
                        total += 64 + image.format.len() + image.data.len();
                    }
                }
            }
        }
        // Leave headroom for JSON escaping without triggering a 2x Vec growth.
        total + total / 6
    }
}

// One assembled HTTP call: the body is serialized bytes, ready for the pipe.
#[derive(Debug, Clone)]
pub struct WireRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Arc<Vec<u8>>,
}

// Where a decode puts what it hears. The caller routes each half onward.
pub trait Output {
    fn stream(&mut self, piece: Stream);
    fn block(&mut self, block: Block);
    // Drop this lap's buffered, unlanded pieces so a retry starts clean.
    fn reset(&mut self) {}
}

pub trait Protocol: Send + Sync {
    // Serialize one call for this host into bytes ready for the pipe.
    fn request(&self, endpoint: &Endpoint, req: &ProtocolRequest<'_>) -> Result<WireRequest>;

    // Read the reply, emitting pieces as they arrive and each block as it closes.
    fn decode(
        &self,
        reader: Box<dyn BufRead>,
        out: &mut dyn Output,
        cancel: &Stop,
    ) -> Result<AssistantMessage>;
}
