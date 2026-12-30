// Google Gemini Generative AI API: request serialization and Protocol implementation, completely self-contained.

use std::collections::BTreeMap;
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

const STRIPPED_SCHEMA_KEYS: &[&str] = &[
    "$schema",
    "$id",
    "$anchor",
    "$dynamicAnchor",
    "$vocabulary",
    "$comment",
    "$defs",
    "definitions",
];

pub struct Gemini;

impl Gemini {
    pub fn new() -> Self {
        Self
    }
}

impl Default for Gemini {
    fn default() -> Self {
        Self::new()
    }
}

impl Protocol for Gemini {
    fn request(&self, endpoint: &Endpoint, req: &ProtocolRequest<'_>) -> Result<WireRequest> {
        let body = write_body(req)?;
        let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        if endpoint.auth_header {
            headers.push(("x-goog-api-key".to_string(), endpoint.api_key.clone()));
        }
        let action = if req.stream {
            "streamGenerateContent?alt=sse"
        } else {
            "generateContent"
        };
        Ok(WireRequest {
            url: format!(
                "{}/models/{}:{}",
                endpoint.base_url.trim_end_matches('/'),
                req.model,
                action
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

fn write_body(req: &ProtocolRequest<'_>) -> Result<Vec<u8>> {
    let mut call_names: BTreeMap<&str, &str> = BTreeMap::new();
    for message in &req.messages {
        if let WireMessage::Assistant { tool_calls, .. } = message {
            for call in tool_calls {
                call_names.insert(call.id.as_ref(), call.name);
            }
        }
    }

    let mut system_parts: Vec<&str> = Vec::new();
    let mut contents: Vec<Content<'_>> = Vec::new();

    for message in &req.messages {
        match message {
            WireMessage::System { content } => {
                if !content.is_empty() {
                    system_parts.push(content);
                }
            }
            WireMessage::User { content } => {
                push_part(&mut contents, "user", Part::Text(content.as_ref()));
            }
            WireMessage::Assistant {
                content,
                tool_calls,
                ..
            } => {
                if let Some(text) = content.filter(|t| !t.is_empty()) {
                    push_part(&mut contents, "model", Part::Text(text));
                }
                for call in tool_calls {
                    push_part(&mut contents, "model", Part::FunctionCall(call));
                }
            }
            WireMessage::Tool {
                tool_call_id,
                content,
                images,
            } => {
                let id = tool_call_id.as_ref();
                let name = call_names.get(id).copied().unwrap_or(id);
                push_part(
                    &mut contents,
                    "user",
                    Part::FunctionResponse { id, name, content },
                );
                for image in *images {
                    push_part(&mut contents, "user", Part::InlineImage(image));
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
            contents: &contents,
        },
    )?;
    Ok(out)
}

fn push_part<'a>(contents: &mut Vec<Content<'a>>, role: &'static str, part: Part<'a>) {
    if let Some(last) = contents.last_mut()
        && last.role == role
    {
        last.parts.push(part);
        return;
    }
    contents.push(Content {
        role,
        parts: vec![part],
    });
}

struct Content<'a> {
    role: &'static str,
    parts: Vec<Part<'a>>,
}

enum Part<'a> {
    Text(&'a str),
    FunctionCall(&'a OutboundCall<'a>),
    FunctionResponse {
        id: &'a str,
        name: &'a str,
        content: &'a str,
    },
    InlineImage(&'a ImagePart),
}

struct Body<'a> {
    req: &'a ProtocolRequest<'a>,
    system: Option<&'a str>,
    contents: &'a [Content<'a>],
}

impl Serialize for Body<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let req = self.req;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("contents", &ContentList(self.contents))?;
        map.serialize_entry("generationConfig", &GenerationConfig { req })?;
        if let Some(system) = self.system {
            map.serialize_entry("systemInstruction", &SystemInstruction(system))?;
        }
        if let Some(tools) = req.tools_json.as_array().filter(|list| !list.is_empty()) {
            map.serialize_entry("tools", &GeminiTools(tools))?;
        }
        map.end()
    }
}

struct SystemInstruction<'a>(&'a str);

impl Serialize for SystemInstruction<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("parts", &SingleTextPart(self.0))?;
        map.end()
    }
}

struct SingleTextPart<'a>(&'a str);

impl Serialize for SingleTextPart<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(1))?;
        seq.serialize_element(&TextPart(self.0))?;
        seq.end()
    }
}

struct TextPart<'a>(&'a str);

impl Serialize for TextPart<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("text", self.0)?;
        map.end()
    }
}

struct GenerationConfig<'a> {
    req: &'a ProtocolRequest<'a>,
}

impl Serialize for GenerationConfig<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let req = self.req;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("maxOutputTokens", &req.max_output_tokens)?;
        if let Some(seed) = req.sampling.seed {
            map.serialize_entry("seed", &seed)?;
        }
        if let Some(temperature) = req.sampling.temperature {
            map.serialize_entry("temperature", &temperature)?;
        }
        if req.effort != Effort::Auto {
            map.serialize_entry("thinkingConfig", &ThinkingConfig(req.effort))?;
        }
        if let Some(top_p) = req.sampling.top_p {
            map.serialize_entry("topP", &top_p)?;
        }
        map.end()
    }
}

struct ThinkingConfig(Effort);

impl Serialize for ThinkingConfig {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        if self.0 == Effort::None {
            let mut map = serializer.serialize_map(Some(1))?;
            map.serialize_entry("thinkingBudget", &0u32)?;
            return map.end();
        }
        let level = match self.0 {
            Effort::Minimal => "MINIMAL",
            Effort::Low => "LOW",
            Effort::Medium => "MEDIUM",
            Effort::High | Effort::Xhigh | Effort::Max => "HIGH",
            Effort::Auto | Effort::None => "LOW",
        };
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("includeThoughts", &true)?;
        map.serialize_entry("thinkingLevel", level)?;
        map.end()
    }
}

struct GeminiTools<'a>(&'a [Value]);

impl Serialize for GeminiTools<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(1))?;
        seq.serialize_element(&FunctionDeclarationGroup(self.0))?;
        seq.end()
    }
}

struct FunctionDeclarationGroup<'a>(&'a [Value]);

impl Serialize for FunctionDeclarationGroup<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("functionDeclarations", &FunctionDeclarations(self.0))?;
        map.end()
    }
}

struct FunctionDeclarations<'a>(&'a [Value]);

impl Serialize for FunctionDeclarations<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for tool in self.0 {
            seq.serialize_element(&FunctionDeclaration(tool))?;
        }
        seq.end()
    }
}

struct FunctionDeclaration<'a>(&'a Value);

impl Serialize for FunctionDeclaration<'_> {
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
        if let Some(name) = obj.get("name") {
            map.serialize_entry("name", name)?;
        }
        if let Some(params) = obj.get("parameters") {
            map.serialize_entry("parameters", &sanitize_schema(params))?;
        }
        map.end()
    }
}

// Strip JSON Schema meta keys that Gemini rejects and rewrite `const` into a single-value `enum`.
fn sanitize_schema(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(sanitize_schema).collect()),
        Value::Object(obj) => {
            let mut out = Map::new();
            for (k, v) in obj {
                if STRIPPED_SCHEMA_KEYS.contains(&k.as_str()) {
                    continue;
                }
                if k == "const" {
                    out.entry("enum".to_string())
                        .or_insert_with(|| Value::Array(vec![v.clone()]));
                    continue;
                }
                out.insert(k.clone(), sanitize_schema(v));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

struct ContentList<'a>(&'a [Content<'a>]);

impl Serialize for ContentList<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for content in self.0 {
            seq.serialize_element(&ContentEntry(content))?;
        }
        seq.end()
    }
}

struct ContentEntry<'a>(&'a Content<'a>);

impl Serialize for ContentEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("parts", &PartList(&self.0.parts))?;
        map.serialize_entry("role", self.0.role)?;
        map.end()
    }
}

struct PartList<'a>(&'a [Part<'a>]);

impl Serialize for PartList<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for part in self.0 {
            seq.serialize_element(&PartEntry(part))?;
        }
        seq.end()
    }
}

struct PartEntry<'a>(&'a Part<'a>);

impl Serialize for PartEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self.0 {
            Part::Text(text) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("text", text)?;
                map.end()
            }
            Part::FunctionCall(call) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("functionCall", &FunctionCallBody(call))?;
                map.end()
            }
            Part::FunctionResponse { id, name, content } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry(
                    "functionResponse",
                    &FunctionResponseBody { id, name, content },
                )?;
                map.end()
            }
            Part::InlineImage(image) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("inlineData", &InlineDataBody(image))?;
                map.end()
            }
        }
    }
}

struct FunctionCallBody<'a>(&'a OutboundCall<'a>);

impl Serialize for FunctionCallBody<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let args = serde_json::from_str::<Value>(self.0.arguments)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| Value::Object(Map::new()));
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("args", &args)?;
        map.serialize_entry("id", self.0.id.as_ref())?;
        map.serialize_entry("name", self.0.name)?;
        map.end()
    }
}

struct FunctionResponseBody<'a> {
    id: &'a str,
    name: &'a str,
    content: &'a str,
}

impl Serialize for FunctionResponseBody<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("id", self.id)?;
        map.serialize_entry("name", self.name)?;
        map.serialize_entry("response", &OutputField(self.content))?;
        map.end()
    }
}

struct OutputField<'a>(&'a str);

impl Serialize for OutputField<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("output", self.0)?;
        map.end()
    }
}

struct InlineDataBody<'a>(&'a ImagePart);

impl Serialize for InlineDataBody<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mime_type = format!("image/{}", self.0.format);
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("data", &self.0.data)?;
        map.serialize_entry("mimeType", &mime_type)?;
        map.end()
    }
}
