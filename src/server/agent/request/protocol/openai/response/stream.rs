// OpenAI Responses API: SSE events in, pieces and blocks out.

use std::io::BufRead;

use anyhow::{Context as _, Result, bail};
use serde_json::Value;

use crate::platform::stop::Stop;
use crate::server::agent::contract::live::Stream;
use crate::server::agent::contract::message::{AssistantMessage, Usage, WireCall};
use crate::server::agent::request::protocol::Output;
use crate::server::agent::request::protocol::blocks;
use crate::server::agent::request::protocol::stream;

struct CallSlot {
    output_index: u64,
    call: WireCall,
}

pub(crate) fn decode(
    mut reader: Box<dyn BufRead>,
    out: &mut dyn Output,
    cancel: &Stop,
) -> Result<AssistantMessage> {
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut finish: Option<String> = None;
    let mut usage = Usage::default();
    let mut slots: Vec<CallSlot> = Vec::new();

    let interrupted = stream::data(reader.as_mut(), cancel, |payload| {
        let event: Value = serde_json::from_str(payload)
            .with_context(|| format!("malformed stream event: {payload}"))?;
        let Some(kind) = event.get("type").and_then(Value::as_str) else {
            return Ok(true);
        };

        match kind {
            "response.output_item.added" => {
                let output_index = event
                    .get("output_index")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let Some(item) = event.get("item") else {
                    return Ok(true);
                };
                if item.get("type").and_then(Value::as_str) == Some("function_call") {
                    let call_id = item
                        .get("call_id")
                        .and_then(Value::as_str)
                        .or_else(|| item.get("id").and_then(Value::as_str))
                        .unwrap_or("");
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                    let initial_args = item.get("arguments").and_then(Value::as_str).unwrap_or("");
                    let slot = slot_mut(&mut slots, output_index);
                    if !call_id.is_empty() {
                        slot.call.id = call_id.to_string();
                    }
                    if !name.is_empty() {
                        slot.call.function.name = name.to_string();
                    }
                    if !initial_args.is_empty() {
                        slot.call.function.arguments.push_str(initial_args);
                        out.stream(Stream::arguments(
                            slot.call.id.clone(),
                            slot.call.function.name.clone(),
                            initial_args.to_string(),
                        ));
                    }
                }
            }
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => {
                if let Some(piece) = event.get("delta").and_then(Value::as_str)
                    && !piece.is_empty()
                {
                    reasoning.push_str(piece);
                    out.stream(Stream::thinking(piece.to_string()));
                }
            }
            "response.reasoning_summary_part.done" => {
                if !reasoning.is_empty() && !reasoning.ends_with("\n\n") {
                    reasoning.push_str("\n\n");
                    out.stream(Stream::thinking("\n\n".to_string()));
                }
            }
            "response.output_text.delta" | "response.refusal.delta" => {
                if let Some(piece) = event.get("delta").and_then(Value::as_str)
                    && !piece.is_empty()
                {
                    content.push_str(piece);
                    out.stream(Stream::text(piece.to_string()));
                }
            }
            "response.function_call_arguments.delta" => {
                let output_index = event
                    .get("output_index")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                if let Some(piece) = event.get("delta").and_then(Value::as_str)
                    && !piece.is_empty()
                {
                    let slot = slot_mut(&mut slots, output_index);
                    slot.call.function.arguments.push_str(piece);
                    out.stream(Stream::arguments(
                        slot.call.id.clone(),
                        slot.call.function.name.clone(),
                        piece.to_string(),
                    ));
                }
            }
            "response.function_call_arguments.done" => {
                let output_index = event
                    .get("output_index")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                if let Some(full) = event.get("arguments").and_then(Value::as_str)
                    && !full.is_empty()
                {
                    let slot = slot_mut(&mut slots, output_index);
                    if slot.call.function.arguments.is_empty() {
                        out.stream(Stream::arguments(
                            slot.call.id.clone(),
                            slot.call.function.name.clone(),
                            full.to_string(),
                        ));
                    }
                    slot.call.function.arguments = full.to_string();
                }
            }
            "response.output_item.done" => {
                let output_index = event
                    .get("output_index")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let Some(item) = event.get("item") else {
                    return Ok(true);
                };
                match item.get("type").and_then(Value::as_str) {
                    Some("function_call") => {
                        let slot = slot_mut(&mut slots, output_index);
                        if let Some(id) = item
                            .get("call_id")
                            .and_then(Value::as_str)
                            .or_else(|| item.get("id").and_then(Value::as_str))
                            && !id.is_empty()
                        {
                            slot.call.id = id.to_string();
                        }
                        if let Some(name) = item.get("name").and_then(Value::as_str)
                            && !name.is_empty()
                        {
                            slot.call.function.name = name.to_string();
                        }
                        if let Some(args) = item.get("arguments").and_then(Value::as_str)
                            && !args.is_empty()
                        {
                            if slot.call.function.arguments.is_empty() {
                                out.stream(Stream::arguments(
                                    slot.call.id.clone(),
                                    slot.call.function.name.clone(),
                                    args.to_string(),
                                ));
                            }
                            slot.call.function.arguments = args.to_string();
                        }
                    }
                    Some("message") => {
                        if content.is_empty()
                            && let Some(parts) = item.get("content").and_then(Value::as_array)
                        {
                            for part in parts {
                                let text = part
                                    .get("text")
                                    .and_then(Value::as_str)
                                    .or_else(|| part.get("refusal").and_then(Value::as_str));
                                if let Some(text) = text
                                    && !text.is_empty()
                                {
                                    content.push_str(text);
                                    out.stream(Stream::text(text.to_string()));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            "response.completed" | "response.incomplete" => {
                if let Some(resp) = event.get("response") {
                    if let Some(u) = resp.get("usage").filter(|v| !v.is_null()) {
                        usage = read_usage(u);
                    }
                    let status = resp
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("completed");
                    let reason = resp
                        .get("incomplete_details")
                        .and_then(|d| d.get("reason"))
                        .and_then(Value::as_str);
                    finish = Some(match reason {
                        Some(r) => format!("{status}.{r}"),
                        None => status.to_string(),
                    });
                }
            }
            "response.failed" => {
                let err = event.get("response").and_then(|r| r.get("error"));
                let code = err
                    .and_then(|e| e.get("code"))
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let msg = err
                    .and_then(|e| e.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("response failed");
                bail!("openai-response failed ({code}): {msg}");
            }
            "error" => {
                let code = event
                    .get("code")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let msg = event
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("stream error");
                bail!("openai-response error ({code}): {msg}");
            }
            _ => {}
        }
        Ok(true)
    })?;

    let indexed = slots
        .into_iter()
        .map(|s| (s.output_index, s.call))
        .collect();
    let placed = blocks::finish_calls(indexed, interrupted, finish.as_deref())?;
    blocks::finish(
        out,
        content,
        reasoning,
        placed,
        usage,
        interrupted,
        finish.as_deref(),
    )
}

fn slot_mut(slots: &mut Vec<CallSlot>, output_index: u64) -> &mut CallSlot {
    if let Some(pos) = slots.iter().position(|s| s.output_index == output_index) {
        return &mut slots[pos];
    }
    slots.push(CallSlot {
        output_index,
        call: WireCall::new(String::new(), String::new(), String::new()),
    });
    slots.last_mut().expect("just pushed")
}

fn read_usage(raw: &Value) -> Usage {
    let number = |key: &str| raw.get(key).and_then(Value::as_u64).unwrap_or(0);
    let input_details = raw.get("input_tokens_details");
    let output_details = raw.get("output_tokens_details");
    Usage {
        prompt: number("input_tokens"),
        completion: number("output_tokens"),
        cached: input_details
            .and_then(|d| d.get("cached_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cache_write: input_details
            .and_then(|d| d.get("cache_write_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        reasoning: output_details
            .and_then(|d| d.get("reasoning_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
    }
}
