// Google Gemini Generative AI API: SSE chunks in, pieces and blocks out.

use std::io::BufRead;

use anyhow::{Context as _, Result, bail};
use serde_json::Value;

use crate::platform::stop::Stop;
use crate::server::agent::request::contract::Kind;
use crate::server::agent::request::live::Stream;
use crate::server::agent::request::message::{AssistantMessage, Usage, WireCall};
use crate::server::agent::request::protocol::blocks;
use crate::server::agent::request::protocol::stream;
use crate::server::agent::request::protocol::{Output, silence};

pub(crate) fn decode(mut reader: Box<dyn BufRead>, out: &mut dyn Output, cancel: &Stop) -> Result<AssistantMessage> {
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut finish: Option<String> = None;
    let mut usage = Usage::default();
    let mut calls: Vec<WireCall> = Vec::new();
    let mut call_seq: u64 = 0;

    let interrupted = stream::data(reader.as_mut(), cancel, |payload| {
        let chunk: Value = serde_json::from_str(payload).with_context(|| format!("malformed stream chunk: {payload}"))?;

        if let Some(err) = chunk.get("error") {
            let msg = err.get("message").and_then(Value::as_str).unwrap_or("stream error");
            bail!("google-gemini error: {msg}");
        }

        if let Some(u) = chunk.get("usageMetadata").filter(|v| !v.is_null()) {
            usage = read_usage(u);
        }

        if let Some(reason) = chunk.get("promptFeedback").and_then(|p| p.get("blockReason")).and_then(Value::as_str) {
            finish = Some(format!("BLOCKED:{reason}"));
        }

        let Some(candidate) = chunk.get("candidates").and_then(|c| c.get(0)) else {
            return Ok(true);
        };

        if let Some(parts) = candidate.get("content").and_then(|c| c.get("parts")).and_then(Value::as_array) {
            for part in parts {
                if let Some(text) = part.get("text").and_then(Value::as_str)
                    && !text.is_empty()
                {
                    let is_thought = part.get("thought").and_then(Value::as_bool).unwrap_or(false);
                    if is_thought {
                        reasoning.push_str(text);
                        out.stream(Stream::thinking(text.to_string()));
                    } else {
                        content.push_str(text);
                        out.stream(Stream::text(text.to_string()));
                    }
                }

                if let Some(fc) = part.get("functionCall") {
                    let name = fc.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                    let provided = fc.get("id").and_then(Value::as_str).filter(|id| !id.is_empty());
                    let duplicate = provided.is_some_and(|id| calls.iter().any(|c| c.id == id));
                    let id = match provided {
                        Some(id) if !duplicate => id.to_string(),
                        _ => {
                            call_seq += 1;
                            format!("{name}_{call_seq}")
                        }
                    };
                    let args = match fc.get("args") {
                        Some(v) if v.is_object() => serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string()),
                        _ => "{}".to_string(),
                    };
                    out.stream(Stream::arguments(id.clone(), name.clone(), args.clone()));
                    calls.push(WireCall::new(id, name, args));
                }
            }
        }

        if let Some(reason) = candidate.get("finishReason").and_then(Value::as_str)
            && !reason.is_empty()
        {
            finish = Some(reason.to_string());
        }
        Ok(true)
    })?;

    if !reasoning.is_empty() {
        out.block(blocks::text(Kind::Reasoning, &reasoning));
    }
    if calls.is_empty() {
        if !content.is_empty() {
            out.block(blocks::assistant(&content));
        } else if !interrupted {
            return Err(silence(finish.as_deref()));
        }
    } else {
        if !content.is_empty() {
            out.block(blocks::assistant(&content));
        }
        for (i, call) in calls.iter().enumerate() {
            out.block(blocks::call(call, i == 0));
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

fn read_usage(raw: &Value) -> Usage {
    let number = |key: &str| raw.get(key).and_then(Value::as_u64).unwrap_or(0);
    let thoughts = number("thoughtsTokenCount");
    Usage {
        prompt: number("promptTokenCount"),
        completion: number("candidatesTokenCount") + thoughts,
        cached: number("cachedContentTokenCount"),
        cache_write: 0,
        reasoning: thoughts,
    }
}
