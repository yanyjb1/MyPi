// The protocol boundary: the endpoint, the request the caller fills, the bytes a call becomes, the trait, and the per-provider factory.

use std::io::BufRead;
use std::sync::Arc;

use anyhow::Result;

use crate::platform::stop::Stop;
use crate::server::config::{Effort, ProtocolId};

use super::super::contract::Block;
use super::super::live::Stream;
use super::super::message::{AssistantMessage, WireMessage};
use super::openai::completion::Completion;
use super::openai::deepseek::Deepseek;

// One protocol for one provider id.
pub(crate) fn build(id: ProtocolId) -> Box<dyn Protocol> {
    match id {
        ProtocolId::Completion => Box::new(Completion::new()),
        ProtocolId::Deepseek => Box::new(Deepseek::new()),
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

// Everything one call sends.
#[derive(Debug, Clone)]
pub struct ProtocolRequest {
    pub model: String,
    pub max_output_tokens: u32,
    pub stream: bool,
    pub messages: Vec<WireMessage>,
    // The session's manuals, already serialized by the one that owns them.
    pub tools_json: Arc<serde_json::Value>,
    // How hard to think; `Auto` leaves the field off the body.
    pub effort: Effort,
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
    fn request(&self, endpoint: &Endpoint, req: &ProtocolRequest) -> Result<WireRequest>;

    // Read the reply, emitting pieces as they arrive and each block as it closes.
    fn decode(
        &self,
        reader: Box<dyn BufRead>,
        out: &mut dyn Output,
        cancel: &Stop,
    ) -> Result<AssistantMessage>;
}
