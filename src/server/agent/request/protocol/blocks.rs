// Block constructors and stream epilogue shared by every protocol decoder.

use anyhow::Result;

use super::super::retry::Failure;
use super::{Output, broken_calls, silence};
use crate::server::agent::contract::message::{AssistantMessage, Usage, WireCall};
use crate::server::agent::contract::types::{Block, Kind};

// A text or thinking block.
pub fn text(kind: Kind, body: &str) -> Block {
    Block {
        kind,
        content: Some(body.to_string()),
        ..Block::default()
    }
}

// A reply's body.
pub fn assistant(body: &str) -> Block {
    text(Kind::Assistant, body)
}

// One call the model placed.
pub fn call(call: &WireCall, first: bool) -> Block {
    Block {
        kind: Kind::ToolRequest,
        call_id: Some(call.id.clone()),
        name: Some(call.name().to_string()),
        args: Some(call.function.arguments.clone()),
        intent: call.intent(),
        first: Some(first),
        ..Block::default()
    }
}

// Sort indexed tool calls, fill incomplete ones on interrupt, or fail when an unbroken stream dropped arguments.
pub(crate) fn finish_calls(
    mut indexed: Vec<(u64, WireCall)>,
    interrupted: bool,
    ending: Option<&str>,
) -> Result<Vec<WireCall>> {
    indexed.sort_by_key(|(idx, _)| *idx);
    let mut calls: Vec<WireCall> = indexed.into_iter().map(|(_, call)| call).collect();
    if interrupted {
        for call in &mut calls {
            if !call.complete() {
                call.function.arguments = "{}".to_string();
            }
        }
        return Ok(calls);
    }
    let declared = calls.len();
    calls.retain(WireCall::complete);
    let dropped = declared - calls.len();
    if dropped > 0 {
        return Err(Failure::BrokenCall {
            detail: broken_calls(dropped, ending),
        }
        .into());
    }
    Ok(calls)
}

// Emit final reasoning, assistant, and tool-request blocks, check for silence, and build the AssistantMessage.
pub(crate) fn finish(
    out: &mut dyn Output,
    content: String,
    reasoning: String,
    calls: Vec<WireCall>,
    usage: Usage,
    interrupted: bool,
    ending: Option<&str>,
) -> Result<AssistantMessage> {
    if !reasoning.is_empty() {
        out.block(text(Kind::Reasoning, &reasoning));
    }
    if calls.is_empty() {
        if !content.is_empty() {
            out.block(assistant(&content));
        } else if !interrupted {
            return Err(silence(ending));
        }
    } else {
        if !content.is_empty() {
            out.block(assistant(&content));
        }
        for (i, c) in calls.iter().enumerate() {
            out.block(call(c, i == 0));
        }
    }
    Ok(AssistantMessage {
        content,
        calls,
        usage,
        reasoning: (!reasoning.is_empty()).then_some(reasoning),
        interrupted,
    })
}
