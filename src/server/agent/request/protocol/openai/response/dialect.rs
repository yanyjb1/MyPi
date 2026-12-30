// OpenAI Responses API: request serialization and Protocol implementation, completely self-contained.

use std::io::BufRead;
use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;

use crate::platform::stop::Stop;
use crate::server::agent::contract::message::{
    AssistantMessage, ImagePart, OutboundCall, WireMessage,
};
use crate::server::agent::request::protocol::{
    Endpoint, Output, Protocol, ProtocolRequest, WireRequest,
};
use crate::server::config::Effort;

use super::stream;

// OpenAI Responses rejects max_output_tokens below 16.
const MIN_OUTPUT_TOKENS: u32 = 16;

pub struct Response;

impl Response {
    pub fn new() -> Self {
        Self
    }
}

impl Default for Response {
    fn default() -> Self {
        Self::new()
    }
}

impl Protocol for Response {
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
            url: format!("{}/responses", endpoint.base_url.trim_end_matches('/')),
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
        map.serialize_entry("input", &InputItems(&req.messages))?;
        map.serialize_entry(
            "max_output_tokens",
            &req.max_output_tokens.max(MIN_OUTPUT_TOKENS),
        )?;
        map.serialize_entry("model", req.model)?;
        if req.effort != Effort::Auto {
            map.serialize_entry("reasoning", &ReasoningConfig(req.effort))?;
        }
        map.serialize_entry("store", &false)?;
        map.serialize_entry("stream", &req.stream)?;
        if let Some(temperature) = req.sampling.temperature {
            map.serialize_entry("temperature", &temperature)?;
        }
        if let Some(tools) = req.tools_json.as_array().filter(|list| !list.is_empty()) {
            map.serialize_entry("tools", &FlatTools(tools))?;
        }
        if let Some(top_p) = req.sampling.top_p {
            map.serialize_entry("top_p", &top_p)?;
        }
        map.end()
    }
}

struct ReasoningConfig(Effort);

impl Serialize for ReasoningConfig {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let effort = match self.0 {
            Effort::Max => "xhigh",
            other => other.as_str(),
        };
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("effort", effort)?;
        map.serialize_entry("summary", "auto")?;
        map.end()
    }
}

// Responses API takes flat function tools: `{ type: "function", name, description, parameters }`.
struct FlatTools<'a>(&'a [Value]);

impl Serialize for FlatTools<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for tool in self.0 {
            seq.serialize_element(&FlatTool(tool))?;
        }
        seq.end()
    }
}

struct FlatTool<'a>(&'a Value);

impl Serialize for FlatTool<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let Some(func) = self.0.get("function").and_then(Value::as_object) else {
            return self.0.serialize(serializer);
        };
        let mut map = serializer.serialize_map(None)?;
        if let Some(desc) = func.get("description") {
            map.serialize_entry("description", desc)?;
        }
        if let Some(name) = func.get("name") {
            map.serialize_entry("name", name)?;
        }
        if let Some(params) = func.get("parameters") {
            map.serialize_entry("parameters", params)?;
        }
        map.serialize_entry("type", "function")?;
        map.end()
    }
}

struct InputItems<'a>(&'a [WireMessage<'a>]);

impl Serialize for InputItems<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(None)?;
        for message in self.0 {
            match message {
                WireMessage::System { content } => {
                    seq.serialize_element(&SystemItem { content })?;
                }
                WireMessage::User { content } => {
                    seq.serialize_element(&UserItem {
                        content: content.as_ref(),
                    })?;
                }
                WireMessage::Assistant {
                    content,
                    tool_calls,
                    ..
                } => {
                    if let Some(text) = content.filter(|t| !t.is_empty()) {
                        seq.serialize_element(&AssistantTextItem { text })?;
                    }
                    for call in tool_calls {
                        seq.serialize_element(&FunctionCallItem(call))?;
                    }
                }
                WireMessage::Tool {
                    tool_call_id,
                    content,
                    images,
                } => {
                    seq.serialize_element(&FunctionOutputItem {
                        call_id: tool_call_id.as_ref(),
                        content,
                        images,
                    })?;
                }
            }
        }
        seq.end()
    }
}

struct SystemItem<'a> {
    content: &'a str,
}

impl Serialize for SystemItem<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("content", self.content)?;
        map.serialize_entry("role", "system")?;
        map.end()
    }
}

struct UserItem<'a> {
    content: &'a str,
}

impl Serialize for UserItem<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("content", &SingleInputText(self.content))?;
        map.serialize_entry("role", "user")?;
        map.end()
    }
}

struct SingleInputText<'a>(&'a str);

impl Serialize for SingleInputText<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(1))?;
        seq.serialize_element(&InputTextPart(self.0))?;
        seq.end()
    }
}

struct InputTextPart<'a>(&'a str);

impl Serialize for InputTextPart<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("text", self.0)?;
        map.serialize_entry("type", "input_text")?;
        map.end()
    }
}

struct AssistantTextItem<'a> {
    text: &'a str,
}

impl Serialize for AssistantTextItem<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(4))?;
        map.serialize_entry("content", &SingleOutputText(self.text))?;
        map.serialize_entry("role", "assistant")?;
        map.serialize_entry("status", "completed")?;
        map.serialize_entry("type", "message")?;
        map.end()
    }
}

struct SingleOutputText<'a>(&'a str);

impl Serialize for SingleOutputText<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(1))?;
        seq.serialize_element(&OutputTextPart(self.0))?;
        seq.end()
    }
}

struct OutputTextPart<'a>(&'a str);

impl Serialize for OutputTextPart<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let empty: [&str; 0] = [];
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("annotations", &empty)?;
        map.serialize_entry("text", self.0)?;
        map.serialize_entry("type", "output_text")?;
        map.end()
    }
}

struct FunctionCallItem<'a>(&'a OutboundCall<'a>);

impl Serialize for FunctionCallItem<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(5))?;
        map.serialize_entry("arguments", self.0.arguments)?;
        map.serialize_entry("call_id", self.0.id.as_ref())?;
        map.serialize_entry("name", self.0.name)?;
        map.serialize_entry("status", "completed")?;
        map.serialize_entry("type", "function_call")?;
        map.end()
    }
}

struct FunctionOutputItem<'a> {
    call_id: &'a str,
    content: &'a str,
    images: &'a [ImagePart],
}

impl Serialize for FunctionOutputItem<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("call_id", self.call_id)?;
        if self.images.is_empty() {
            map.serialize_entry("output", self.content)?;
        } else {
            map.serialize_entry(
                "output",
                &ToolOutputParts {
                    text: self.content,
                    images: self.images,
                },
            )?;
        }
        map.serialize_entry("type", "function_call_output")?;
        map.end()
    }
}

struct ToolOutputParts<'a> {
    text: &'a str,
    images: &'a [ImagePart],
}

impl Serialize for ToolOutputParts<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let count = usize::from(!self.text.is_empty()) + self.images.len();
        let mut seq = serializer.serialize_seq(Some(count))?;
        if !self.text.is_empty() {
            seq.serialize_element(&InputTextPart(self.text))?;
        }
        for image in self.images {
            seq.serialize_element(&InputImagePart(image))?;
        }
        seq.end()
    }
}

struct InputImagePart<'a>(&'a ImagePart);

impl Serialize for InputImagePart<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let url = format!("data:image/{};base64,{}", self.0.format, self.0.data);
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("detail", "auto")?;
        map.serialize_entry("image_url", &url)?;
        map.serialize_entry("type", "input_image")?;
        map.end()
    }
}
