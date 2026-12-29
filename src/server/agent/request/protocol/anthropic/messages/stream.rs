// Anthropic Messages API: SSE events in, pieces and blocks out.

use std::io::BufRead;

use anyhow::{Context as _, Result, bail};
use serde_json::Value;

use crate::platform::stop::Stop;
use crate::server::agent::request::contract::Kind;
use crate::server::agent::request::live::Stream;
use crate::server::agent::request::message::{AssistantMessage, Usage, WireCall};
use crate::server::agent::request::protocol::blocks;
use crate::server::agent::request::protocol::stream;
use crate::server::agent::request::protocol::{Output, broken_calls, silence};
use crate::server::agent::request::retry::Failure;

struct ToolSlot {
    index: u64,
    call: WireCall,
    initial_input: Option<String>,
    saw_delta: bool,
}

#[derive(Default)]
struct RawUsage {
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
    reasoning: u64,
}

impl RawUsage {
    fn absorb(&mut self, raw: &Value) {
        if let Some(v) = raw.get("input_tokens").and_then(Value::as_u64) {
            self.input = v;
        }
        if let Some(v) = raw.get("output_tokens").and_then(Value::as_u64) {
            self.output = v;
        }
        if let Some(v) = raw.get("cache_read_input_tokens").and_then(Value::as_u64) {
            self.cache_read = v;
        }
        if let Some(v) = raw.get("cache_creation_input_tokens").and_then(Value::as_u64) {
            self.cache_write = v;
        }
        if let Some(v) = raw.get("output_tokens_details").and_then(|d| d.get("thinking_tokens")).and_then(Value::as_u64) {
            self.reasoning = v;
        }
    }

    // Dayan computes uncached input as `prompt - cached`, so `prompt` holds Anthropic's `input_tokens + cache_read`.
    fn into_usage(self) -> Usage {
        Usage {
            prompt: self.input + self.cache_read,
            completion: self.output,
            cached: self.cache_read,
            cache_write: self.cache_write,
            reasoning: self.reasoning,
        }
    }
}

pub(crate) fn decode(mut reader: Box<dyn BufRead>, out: &mut dyn Output, cancel: &Stop) -> Result<AssistantMessage> {
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut finish: Option<String> = None;
    let mut raw_usage = RawUsage::default();
    let mut slots: Vec<ToolSlot> = Vec::new();

    let interrupted = stream::data(reader.as_mut(), cancel, |payload| {
        let event: Value = serde_json::from_str(payload).with_context(|| format!("malformed stream event: {payload}"))?;
        let Some(kind) = event.get("type").and_then(Value::as_str) else {
            return Ok(true);
        };

        match kind {
            "message_start" => {
                if let Some(u) = event.get("message").and_then(|m| m.get("usage")) {
                    raw_usage.absorb(u);
                }
            }
            "content_block_start" => {
                let index = event.get("index").and_then(Value::as_u64).unwrap_or(0);
                let Some(block) = event.get("content_block") else {
                    return Ok(true);
                };
                match block.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(text) = block.get("text").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            content.push_str(text);
                            out.stream(Stream::text(text.to_string()));
                        }
                    }
                    Some("thinking") => {
                        if let Some(text) = block.get("thinking").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            reasoning.push_str(text);
                            out.stream(Stream::thinking(text.to_string()));
                        }
                    }
                    Some("tool_use") => {
                        let id = block.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                        let name = block.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                        let initial_input = block
                            .get("input")
                            .filter(|v| v.as_object().is_some_and(|o| !o.is_empty()))
                            .and_then(|v| serde_json::to_string(v).ok());
                        slots.push(ToolSlot {
                            index,
                            call: WireCall::new(id, name, String::new()),
                            initial_input,
                            saw_delta: false,
                        });
                    }
                    _ => {}
                }
            }
            "content_block_delta" => {
                let index = event.get("index").and_then(Value::as_u64).unwrap_or(0);
                let Some(delta) = event.get("delta") else {
                    return Ok(true);
                };
                match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(text) = delta.get("text").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            content.push_str(text);
                            out.stream(Stream::text(text.to_string()));
                        }
                    }
                    Some("thinking_delta") => {
                        if let Some(text) = delta.get("thinking").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            reasoning.push_str(text);
                            out.stream(Stream::thinking(text.to_string()));
                        }
                    }
                    Some("input_json_delta") => {
                        if let Some(piece) = delta.get("partial_json").and_then(Value::as_str)
                            && !piece.is_empty()
                            && let Some(slot) = slots.iter_mut().find(|s| s.index == index)
                        {
                            slot.saw_delta = true;
                            slot.call.function.arguments.push_str(piece);
                            out.stream(Stream::arguments(slot.call.id.clone(), slot.call.function.name.clone(), piece.to_string()));
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let index = event.get("index").and_then(Value::as_u64).unwrap_or(0);
                if let Some(slot) = slots.iter_mut().find(|s| s.index == index)
                    && !slot.saw_delta
                {
                    let args = slot.initial_input.take().unwrap_or_else(|| "{}".to_string());
                    slot.call.function.arguments = args.clone();
                    out.stream(Stream::arguments(slot.call.id.clone(), slot.call.function.name.clone(), args));
                }
            }
            "message_delta" => {
                if let Some(reason) = event.get("delta").and_then(|d| d.get("stop_reason")).and_then(Value::as_str) {
                    finish = Some(reason.to_string());
                }
                if let Some(u) = event.get("usage") {
                    raw_usage.absorb(u);
                }
            }
            "message_stop" => return Ok(false),
            "error" => {
                let err = event.get("error");
                let kind = err.and_then(|e| e.get("type")).and_then(Value::as_str).unwrap_or("error");
                let msg = err.and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or("stream error");
                bail!("anthropic-messages error ({kind}): {msg}");
            }
            _ => {}
        }
        Ok(true)
    })?;

    let placed = finish_calls(slots, interrupted, finish.as_deref())?;
    if !reasoning.is_empty() {
        out.block(blocks::text(Kind::Reasoning, &reasoning));
    }
    if placed.is_empty() {
        if !content.is_empty() {
            out.block(blocks::assistant(&content));
        } else if !interrupted {
            return Err(silence(finish.as_deref()));
        }
    } else {
        if !content.is_empty() {
            out.block(blocks::assistant(&content));
        }
        for (i, call) in placed.iter().enumerate() {
            out.block(blocks::call(call, i == 0));
        }
    }

    Ok(AssistantMessage {
        content,
        calls: placed,
        usage: raw_usage.into_usage(),
        reasoning: (!reasoning.is_empty()).then_some(reasoning),
        interrupted,
    })
}

fn finish_calls(mut slots: Vec<ToolSlot>, interrupted: bool, ending: Option<&str>) -> Result<Vec<WireCall>> {
    slots.sort_by_key(|s| s.index);
    let mut calls: Vec<WireCall> = slots.into_iter().map(|s| s.call).collect();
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
        return Err(Failure::BrokenCall { detail: broken_calls(dropped, ending) }.into());
    }
    Ok(calls)
}
