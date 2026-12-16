// DeepSeek's wire: its own body bytes and its streaming decode.

use crate::platform::stop::Stop;
use std::io::BufRead;
use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;

use crate::server::agent::request::contract::Kind;
use crate::server::agent::request::live::Stream;
use crate::server::agent::request::message::{
    AssistantMessage, ImagePart, OutboundCall, Usage, WireMessage,
};
use crate::server::agent::request::protocol::blocks;
use crate::server::agent::request::protocol::stitch::Calls;
use crate::server::agent::request::protocol::stream;
use crate::server::agent::request::protocol::{
    Endpoint, Output, Protocol, ProtocolRequest, WireRequest, silence,
};
use crate::server::config::Effort;

pub struct Deepseek;

impl Deepseek {
    pub fn new() -> Self {
        Self
    }
}

impl Default for Deepseek {
    fn default() -> Self {
        Self::new()
    }
}

impl Protocol for Deepseek {
    fn request(&self, endpoint: &Endpoint, req: &ProtocolRequest<'_>) -> Result<WireRequest> {
        let body = write_body(req)?;
        let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        if endpoint.auth_header {
            headers.push((
                "Authorization".to_string(),
                format!("Bearer {}", endpoint.api_key),
            ));
        }
        Ok(WireRequest {
            url: format!(
                "{}/chat/completions",
                endpoint.base_url.trim_end_matches('/')
            ),
            headers,
            body: Arc::new(body),
        })
    }

    fn decode(
        &self,
        mut reader: Box<dyn BufRead>,
        out: &mut dyn Output,
        cancel: &Stop,
    ) -> Result<AssistantMessage> {
        let mut content = String::new();
        let mut reasoning = String::new();
        let mut usage = Usage::default();
        let mut calls = Calls::default();
        let mut finish: Option<String> = None;

        let interrupted = stream::data(reader.as_mut(), cancel, |payload| {
            let chunk: Value = serde_json::from_str(payload)?;

            if let Some(u) = chunk.get("usage").filter(|v| !v.is_null()) {
                usage = read_usage(u);
            }

            let Some(choice) = chunk.get("choices").and_then(|c| c.get(0)) else {
                return Ok(true);
            };
            let delta = &choice["delta"];
            if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
                finish = Some(reason.to_string());
            }

            if let Some(piece) = delta.get("reasoning_content").and_then(Value::as_str)
                && !piece.is_empty()
            {
                reasoning.push_str(piece);
                out.stream(Stream::thinking(piece.to_string()));
            }
            if let Some(piece) = delta.get("content").and_then(Value::as_str)
                && !piece.is_empty()
            {
                content.push_str(piece);
                out.stream(Stream::text(piece.to_string()));
            }
            calls.feed(delta, &mut |call_id, name, text| {
                out.stream(Stream::arguments(
                    call_id.to_string(),
                    name.to_string(),
                    text.to_string(),
                ));
            })?;
            Ok(true)
        })?;

        let placed = calls.finish(interrupted, finish.as_deref())?;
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
            usage,
            reasoning: (!reasoning.is_empty()).then_some(reasoning),
            interrupted,
        })
    }
}

// The body is written straight into bytes: model, messages, streaming, the token ceiling, the tools.
fn write_body(req: &ProtocolRequest<'_>) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(req.estimated_body_bytes());
    serde_json::to_writer(&mut out, &Body { req })?;
    Ok(out)
}

struct Body<'a> {
    req: &'a ProtocolRequest<'a>,
}

impl Serialize for Body<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let req = self.req;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("max_tokens", &req.max_output_tokens)?;
        map.serialize_entry("messages", &Messages(&req.messages))?;
        map.serialize_entry("model", req.model)?;
        // `Auto` names no rung: the field stays off the body and the host keeps its default.
        if req.effort != Effort::Auto {
            map.serialize_entry("reasoning_effort", req.effort.as_str())?;
        }
        if let Some(seed) = req.sampling.seed {
            map.serialize_entry("seed", &seed)?;
        }
        map.serialize_entry("stream", &req.stream)?;
        if let Some(temperature) = req.sampling.temperature {
            map.serialize_entry("temperature", &temperature)?;
        }
        if req
            .tools_json
            .as_array()
            .is_some_and(|list| !list.is_empty())
        {
            map.serialize_entry("tools", req.tools_json)?;
        }
        if let Some(top_p) = req.sampling.top_p {
            map.serialize_entry("top_p", &top_p)?;
        }
        map.end()
    }
}

// The message list, streamed directly into JSON without intermediate Value trees.
struct Messages<'a>(&'a [WireMessage<'a>]);

impl Serialize for Messages<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for message in self.0 {
            seq.serialize_element(&MessageEntry(message))?;
        }
        seq.end()
    }
}

struct MessageEntry<'a>(&'a WireMessage<'a>);

impl Serialize for MessageEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self.0 {
            WireMessage::System { content } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("content", content)?;
                map.serialize_entry("role", "system")?;
                map.end()
            }
            WireMessage::User { content } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("content", content.as_ref())?;
                map.serialize_entry("role", "user")?;
                map.end()
            }
            WireMessage::Assistant {
                content,
                tool_calls,
                reasoning,
            } => {
                let len = if tool_calls.is_empty() { 3 } else { 4 };
                let mut map = serializer.serialize_map(Some(len))?;
                let text = content.filter(|t| !t.is_empty());
                map.serialize_entry("content", &text)?;
                map.serialize_entry("reasoning_content", reasoning.unwrap_or(""))?;
                map.serialize_entry("role", "assistant")?;
                if !tool_calls.is_empty() {
                    map.serialize_entry("tool_calls", &CallList(tool_calls))?;
                }
                map.end()
            }
            WireMessage::Tool {
                tool_call_id,
                content,
                images,
            } => {
                let mut map = serializer.serialize_map(Some(3))?;
                if images.is_empty() {
                    map.serialize_entry("content", content)?;
                } else {
                    map.serialize_entry(
                        "content",
                        &ToolParts {
                            text: content,
                            images,
                        },
                    )?;
                }
                map.serialize_entry("role", "tool")?;
                map.serialize_entry("tool_call_id", tool_call_id.as_ref())?;
                map.end()
            }
        }
    }
}

struct CallList<'a>(&'a [OutboundCall<'a>]);

impl Serialize for CallList<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for call in self.0 {
            seq.serialize_element(&CallEntry(call))?;
        }
        seq.end()
    }
}

struct CallEntry<'a>(&'a OutboundCall<'a>);

impl Serialize for CallEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("function", &FunctionEntry(self.0))?;
        map.serialize_entry("id", self.0.id.as_ref())?;
        map.serialize_entry("type", "function")?;
        map.end()
    }
}

struct FunctionEntry<'a>(&'a OutboundCall<'a>);

impl Serialize for FunctionEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("arguments", self.0.arguments)?;
        map.serialize_entry("name", self.0.name)?;
        map.end()
    }
}

struct ToolParts<'a> {
    text: &'a str,
    images: &'a [ImagePart],
}

impl Serialize for ToolParts<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(1 + self.images.len()))?;
        seq.serialize_element(&TextPart(self.text))?;
        for image in self.images {
            seq.serialize_element(&ImagePartEntry(image))?;
        }
        seq.end()
    }
}

struct TextPart<'a>(&'a str);

impl Serialize for TextPart<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("text", self.0)?;
        map.serialize_entry("type", "text")?;
        map.end()
    }
}

struct ImagePartEntry<'a>(&'a ImagePart);

impl Serialize for ImagePartEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("image_url", &ImageUrlEntry(self.0))?;
        map.serialize_entry("type", "image_url")?;
        map.end()
    }
}

struct ImageUrlEntry<'a>(&'a ImagePart);

impl Serialize for ImageUrlEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let url = format!("data:image/{};base64,{}", self.0.format, self.0.data);
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("url", &url)?;
        map.end()
    }
}

fn read_usage(raw: &Value) -> Usage {
    let number = |key: &str| raw.get(key).and_then(Value::as_u64).unwrap_or(0);
    Usage {
        prompt: number("prompt_tokens"),
        completion: number("completion_tokens"),
        cached: number("prompt_cache_hit_tokens"),
        cache_write: 0,
        reasoning: raw
            .get("completion_tokens_details")
            .and_then(|d| d.get("reasoning_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
    }
}
