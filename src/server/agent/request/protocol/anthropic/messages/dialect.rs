// Anthropic Messages API: request serialization and Protocol implementation, completely self-contained.

use std::io::BufRead;
use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::platform::stop::Stop;
use crate::server::agent::contract::message::{
    AssistantMessage, ImagePart, OutboundCall, WireMessage,
};
use crate::server::agent::request::protocol::{
    Endpoint, Output, Protocol, ProtocolRequest, WireRequest,
};
use crate::server::config::Effort;

use super::stream;

const ANTHROPIC_VERSION: &str = "2023-06-01";

pub struct Messages;

impl Messages {
    pub fn new() -> Self {
        Self
    }
}

impl Default for Messages {
    fn default() -> Self {
        Self::new()
    }
}

impl Protocol for Messages {
    fn request(&self, endpoint: &Endpoint, req: &ProtocolRequest<'_>) -> Result<WireRequest> {
        let body = write_body(req)?;
        let mut headers = vec![
            ("Content-Type".to_string(), "application/json".to_string()),
            (
                "anthropic-version".to_string(),
                ANTHROPIC_VERSION.to_string(),
            ),
        ];
        if endpoint.auth_header {
            headers.push(("x-api-key".to_string(), endpoint.api_key.clone()));
        }
        Ok(WireRequest {
            url: format!("{}/messages", endpoint.base_url.trim_end_matches('/')),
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
    let mut system_parts: Vec<&str> = Vec::new();
    let mut turns: Vec<Turn<'_>> = Vec::new();

    for message in &req.messages {
        match message {
            WireMessage::System { content } => {
                if !content.is_empty() {
                    system_parts.push(content);
                }
            }
            WireMessage::User { content } => {
                push_user_block(&mut turns, UserBlock::Text(content.as_ref()));
            }
            WireMessage::Tool {
                tool_call_id,
                content,
                images,
            } => {
                push_user_block(
                    &mut turns,
                    UserBlock::ToolResult {
                        id: tool_call_id.as_ref(),
                        content,
                        images,
                    },
                );
            }
            WireMessage::Assistant {
                content,
                tool_calls,
                ..
            } => {
                let mut blocks: Vec<AssistantBlock<'_>> = Vec::new();
                if let Some(text) = content.filter(|t| !t.is_empty()) {
                    blocks.push(AssistantBlock::Text(text));
                }
                for call in tool_calls {
                    blocks.push(AssistantBlock::ToolUse(call));
                }
                if blocks.is_empty() {
                    continue;
                }
                if let Some(Turn::Assistant(existing)) = turns.last_mut() {
                    existing.extend(blocks);
                } else {
                    turns.push(Turn::Assistant(blocks));
                }
            }
        }
    }

    let system = if system_parts.is_empty() {
        None
    } else {
        Some(system_parts.join("\n\n"))
    };
    let mut out = Vec::with_capacity(req.estimated_body_bytes());
    serde_json::to_writer(
        &mut out,
        &Body {
            req,
            system: system.as_deref(),
            turns: &turns,
        },
    )?;
    Ok(out)
}

fn push_user_block<'a>(turns: &mut Vec<Turn<'a>>, block: UserBlock<'a>) {
    if let Some(Turn::User(existing)) = turns.last_mut() {
        existing.push(block);
    } else {
        turns.push(Turn::User(vec![block]));
    }
}

enum Turn<'a> {
    User(Vec<UserBlock<'a>>),
    Assistant(Vec<AssistantBlock<'a>>),
}

enum UserBlock<'a> {
    Text(&'a str),
    ToolResult {
        id: &'a str,
        content: &'a str,
        images: &'a [ImagePart],
    },
}

enum AssistantBlock<'a> {
    Text(&'a str),
    ToolUse(&'a OutboundCall<'a>),
}

struct Body<'a> {
    req: &'a ProtocolRequest<'a>,
    system: Option<&'a str>,
    turns: &'a [Turn<'a>],
}

impl Serialize for Body<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let req = self.req;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("max_tokens", &req.max_output_tokens)?;
        map.serialize_entry("messages", &TurnList(self.turns))?;
        map.serialize_entry("model", req.model)?;
        if req.effort != Effort::Auto && req.effort != Effort::None {
            map.serialize_entry("output_config", &OutputConfig(req.effort))?;
        }
        map.serialize_entry("stream", &req.stream)?;
        if let Some(system) = self.system {
            map.serialize_entry("system", system)?;
        }
        if let Some(temperature) = req.sampling.temperature {
            map.serialize_entry("temperature", &temperature)?;
        }
        if req.effort != Effort::Auto {
            map.serialize_entry("thinking", &ThinkingConfig(req.effort))?;
        }
        if let Some(tools) = req.tools_json.as_array().filter(|list| !list.is_empty()) {
            map.serialize_entry("tools", &AnthropicTools(tools))?;
        }
        if let Some(top_p) = req.sampling.top_p {
            map.serialize_entry("top_p", &top_p)?;
        }
        map.end()
    }
}

struct ThinkingConfig(Effort);

impl Serialize for ThinkingConfig {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let kind = if self.0 == Effort::None {
            "disabled"
        } else {
            "adaptive"
        };
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("type", kind)?;
        map.end()
    }
}

struct OutputConfig(Effort);

impl Serialize for OutputConfig {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let effort = match self.0 {
            Effort::Minimal => "low",
            other => other.as_str(),
        };
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("effort", effort)?;
        map.end()
    }
}

struct AnthropicTools<'a>(&'a [Value]);

impl Serialize for AnthropicTools<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for tool in self.0 {
            seq.serialize_element(&AnthropicTool(tool))?;
        }
        seq.end()
    }
}

struct AnthropicTool<'a>(&'a Value);

impl Serialize for AnthropicTool<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let source = self
            .0
            .get("function")
            .and_then(Value::as_object)
            .or_else(|| self.0.as_object());
        let Some(obj) = source else {
            return self.0.serialize(serializer);
        };
        let mut map = serializer.serialize_map(None)?;
        if let Some(desc) = obj.get("description") {
            map.serialize_entry("description", desc)?;
        }
        if let Some(schema) = obj.get("input_schema").or_else(|| obj.get("parameters")) {
            map.serialize_entry("input_schema", schema)?;
        } else {
            let empty = Value::Object(Map::from_iter([(
                "type".to_string(),
                Value::String("object".to_string()),
            )]));
            map.serialize_entry("input_schema", &empty)?;
        }
        if let Some(name) = obj.get("name") {
            map.serialize_entry("name", name)?;
        }
        map.end()
    }
}

struct TurnList<'a>(&'a [Turn<'a>]);

impl Serialize for TurnList<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for turn in self.0 {
            seq.serialize_element(&TurnEntry(turn))?;
        }
        seq.end()
    }
}

struct TurnEntry<'a>(&'a Turn<'a>);

impl Serialize for TurnEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        match self.0 {
            Turn::User(blocks) => {
                if let [UserBlock::Text(text)] = blocks.as_slice() {
                    map.serialize_entry("content", text)?;
                } else {
                    map.serialize_entry("content", &UserBlocks(blocks))?;
                }
                map.serialize_entry("role", "user")?;
            }
            Turn::Assistant(blocks) => {
                map.serialize_entry("content", &AssistantBlocks(blocks))?;
                map.serialize_entry("role", "assistant")?;
            }
        }
        map.end()
    }
}

struct UserBlocks<'a>(&'a [UserBlock<'a>]);

impl Serialize for UserBlocks<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for block in self.0 {
            seq.serialize_element(&UserBlockEntry(block))?;
        }
        seq.end()
    }
}

struct UserBlockEntry<'a>(&'a UserBlock<'a>);

impl Serialize for UserBlockEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self.0 {
            UserBlock::Text(text) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("text", text)?;
                map.serialize_entry("type", "text")?;
                map.end()
            }
            UserBlock::ToolResult {
                id,
                content,
                images,
            } => {
                let mut map = serializer.serialize_map(Some(3))?;
                if images.is_empty() {
                    map.serialize_entry("content", content)?;
                } else {
                    map.serialize_entry(
                        "content",
                        &ToolResultParts {
                            text: content,
                            images,
                        },
                    )?;
                }
                map.serialize_entry("tool_use_id", id)?;
                map.serialize_entry("type", "tool_result")?;
                map.end()
            }
        }
    }
}

struct ToolResultParts<'a> {
    text: &'a str,
    images: &'a [ImagePart],
}

impl Serialize for ToolResultParts<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let count = usize::from(!self.text.is_empty()) + self.images.len();
        let mut seq = serializer.serialize_seq(Some(count))?;
        if !self.text.is_empty() {
            seq.serialize_element(&TextPart(self.text))?;
        }
        for image in self.images {
            seq.serialize_element(&ImageBlock(image))?;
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

struct ImageBlock<'a>(&'a ImagePart);

impl Serialize for ImageBlock<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("source", &ImageSource(self.0))?;
        map.serialize_entry("type", "image")?;
        map.end()
    }
}

struct ImageSource<'a>(&'a ImagePart);

impl Serialize for ImageSource<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let media_type = format!("image/{}", self.0.format);
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("data", &self.0.data)?;
        map.serialize_entry("media_type", &media_type)?;
        map.serialize_entry("type", "base64")?;
        map.end()
    }
}

struct AssistantBlocks<'a>(&'a [AssistantBlock<'a>]);

impl Serialize for AssistantBlocks<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for block in self.0 {
            seq.serialize_element(&AssistantBlockEntry(block))?;
        }
        seq.end()
    }
}

struct AssistantBlockEntry<'a>(&'a AssistantBlock<'a>);

impl Serialize for AssistantBlockEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self.0 {
            AssistantBlock::Text(text) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("text", text)?;
                map.serialize_entry("type", "text")?;
                map.end()
            }
            AssistantBlock::ToolUse(call) => {
                let input = serde_json::from_str::<Value>(call.arguments)
                    .ok()
                    .filter(Value::is_object)
                    .unwrap_or_else(|| Value::Object(Map::new()));
                let mut map = serializer.serialize_map(Some(4))?;
                map.serialize_entry("id", call.id.as_ref())?;
                map.serialize_entry("input", &input)?;
                map.serialize_entry("name", call.name)?;
                map.serialize_entry("type", "tool_use")?;
                map.end()
            }
        }
    }
}
