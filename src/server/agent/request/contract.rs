// Request-side inputs, outputs, and the Ask trait crossing between loop and request.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use anyhow::Result;

use super::transport::link::Link;
use crate::server::agent::contract::live::Event;
use crate::server::agent::contract::message::Usage;
use crate::server::agent::contract::types::{
    BlockSink, Borrow, History, Retention, Stop, ToolCall, ToolResult, Transport,
};
use crate::server::config::{Effort, Sampling};

// Shared per-call context for both lap and compaction requests.
pub struct CallContext {
    pub session: i64,
    pub history: Arc<dyn History>,
    pub transport: Transport,
    pub system: String,
    // The session's manuals, serialized once at booking; the wire body takes a copy.
    pub tools_json: Arc<serde_json::Value>,
    pub stop: Arc<crate::platform::stop::Stop>,
    // This session's connection to its model host, kept across laps.
    pub link: Arc<Link>,
    // The reserved words this session's headers hold; a round mints the rest.
    pub headers: Arc<super::transport::headers::Session>,
    pub live: Sender<Event>,
    pub effort: Effort,
    pub sampling: Sampling,
}

// One lap's input.
pub struct LapInput {
    pub ctx: CallContext,
    pub blocks: Arc<dyn BlockSink>,
}

// One lap's answer.
#[derive(Debug)]
pub struct LapReply {
    pub stop: Stop,
    pub usage: Usage,
    pub calls: Vec<ToolCall>,
}

// One compaction request.
pub struct CompactInput {
    pub ctx: CallContext,
    // The round writing this compaction; its own blocks are not history yet.
    pub turn: i64,
    // How much to keep verbatim; `None` takes the configured default.
    pub retention: Option<Retention>,
    // The instruction this compaction sends, rendered once when the round opened.
    pub instruction: String,
}

// What a compaction returns.
#[derive(Debug)]
pub struct CompactReply {
    pub text: String,
    pub usage: Usage,
    pub borrows: Vec<Borrow>,
}

// One batch of finished calls, as the loop hands it back.
pub struct ResultsInput {
    pub session: i64,
    // For the citations already in use: same content keeps its reference.
    pub history: Arc<dyn History>,
    pub calls: Vec<ToolCall>,
    pub results: Vec<ToolResult>,
}

// The request half, as the loop sees it.
pub trait Ask: Send + Sync {
    fn lap(&self, input: LapInput) -> Result<LapReply>;
    // Write one batch of results as blocks. A call without a result fails the whole batch.
    fn results(&self, input: ResultsInput, blocks: &dyn BlockSink) -> Result<()>;
    fn compact(&self, input: CompactInput) -> Result<CompactReply>;
}
