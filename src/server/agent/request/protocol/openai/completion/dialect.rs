// Chat Completions: the standard body, auth, and decode. No vendor switches.

use crate::platform::stop::Stop;
use std::io::BufRead;
use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;
use serde_json::{Value, json};

use crate::server::agent::request::message::{AssistantMessage, WireMessage};
use crate::server::agent::request::protocol::{
    Endpoint, Output, Protocol, ProtocolRequest, WireRequest,
};
use crate::server::config::Effort;

use super::stream;

pub struct Completion;

impl Completion {
    pub fn new() -> Self {
        Self
    }
}

impl Default for Completion {
    fn default() -> Self {
        Self::new()
    }
}

impl Protocol for Completion {
    fn request(&self, endpoint: &Endpoint, req: &ProtocolRequest) -> Result<WireRequest> {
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
        reader: Box<dyn BufRead>,
        out: &mut dyn Output,
        cancel: &Stop,
    ) -> Result<AssistantMessage> {
        stream::decode(reader, out, cancel)
    }
}

// The body is written straight into bytes, keys in sorted order so the bytes match the old map build: model, messages, streaming usage, the token ceiling, and the tools.
fn write_body(req: &ProtocolRequest) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    serde_json::to_writer(&mut out, &Body { req })?;
    Ok(out)
}

struct Body<'a> {
    req: &'a ProtocolRequest,
}

impl Serialize for Body<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let req = self.req;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("max_completion_tokens", &req.max_output_tokens)?;
        map.serialize_entry("messages", &Messages(&req.messages))?;
        map.serialize_entry("model", &req.model)?;
        // `Auto` names no rung: the field stays off the body and the host keeps its default.
        if req.effort != Effort::Auto {
            map.serialize_entry("reasoning_effort", req.effort.as_str())?;
        }
        map.serialize_entry("stream", &req.stream)?;
        // Without this the stream names no usage at all, and there is no bill to keep.
        if req.stream {
            map.serialize_entry("stream_options", &json!({ "include_usage": true }))?;
        }
        // An empty roster omits the field: strict hosts reject `"tools": []`.
        if req
            .tools_json
            .as_array()
            .is_some_and(|list| !list.is_empty())
        {
            map.serialize_entry("tools", req.tools_json.as_ref())?;
        }
        map.end()
    }
}

// The message list, streamed one entry at a time so no whole-history tree is ever built.
struct Messages<'a>(&'a [WireMessage]);

impl Serialize for Messages<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for message in self.0 {
            let value = serde_json::to_value(message).expect("Message serialization is infallible");
            let value = with_tool_images(value);
            seq.serialize_element(&value)?;
        }
        seq.end()
    }
}

// A tool result carrying images becomes the standard content-parts array; text alone stays a string, so a text-only request keeps its bytes untouched.
fn with_tool_images(mut message: Value) -> Value {
    let Some(object) = message.as_object_mut() else {
        return message;
    };
    if object.get("role").and_then(Value::as_str) != Some("tool") {
        return message;
    }
    let Some(raw) = object.remove("images") else {
        return message;
    };
    let images = raw.as_array().cloned().unwrap_or_default();
    if images.is_empty() {
        return message;
    }
    let text = object
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut parts = vec![json!({ "type": "text", "text": text })];
    for image in images {
        let format = image.get("format").and_then(Value::as_str).unwrap_or("png");
        let data = image
            .get("data")
            .and_then(Value::as_str)
            .unwrap_or_default();
        parts.push(json!({
            "type": "image_url",
            "image_url": { "url": format!("data:image/{format};base64,{data}") },
        }));
    }
    object.insert("content".to_string(), Value::Array(parts));
    message
}
