// The stored message and the wire message: one read-side shape, one outbound shape.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use serde_json::Value;

// One tool-result image: a sniffed format and the file's bytes, base64-encoded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImagePart {
    pub format: String,
    pub data: String,
}
// One stored block, read back. Only what the wire needs; the rest of the columns stay behind.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    User {
        prefix: Option<String>,
        content: String,
        suffix: Option<String>,
    },
    Assistant {
        content: String,
    },
    Reasoning {
        content: String,
    },
    Call {
        call_id: String,
        name: String,
        args: String,
        first: bool,
    },
    Result {
        call_id: String,
        result: String,
        images: Vec<ImagePart>,
    },
}

// ---- the outbound shapes ----

// One conversation message on the wire; borrows stored text whenever no rewrite is needed.
#[derive(Debug, Clone, PartialEq)]
pub enum WireMessage<'a> {
    System {
        content: &'a str,
    },
    User {
        content: Cow<'a, str>,
    },
    Assistant {
        content: Option<&'a str>,
        tool_calls: Vec<OutboundCall<'a>>,
        // Never serialized by default: a protocol decides per host whether it goes out.
        reasoning: Option<&'a str>,
    },
    Tool {
        tool_call_id: Cow<'a, str>,
        content: &'a str,
        images: &'a [ImagePart],
    },
}

// One outbound tool call, borrowing its name and raw JSON arguments from stored history.
#[derive(Debug, Clone, PartialEq)]
pub struct OutboundCall<'a> {
    pub id: Cow<'a, str>,
    pub name: &'a str,
    pub arguments: &'a str,
}

// One call decoded from a stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WireCall {
    pub id: String,
    #[serde(rename = "type", default = "function_kind")]
    pub kind: String,
    pub function: FunctionCall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionCall {
    pub name: String,
    // Raw JSON text: a `Value` round-trip would reorder keys and cost the prefix cache.
    pub arguments: String,
}

impl WireCall {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        arguments: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            kind: function_kind(),
            function: FunctionCall {
                name: name.into(),
                arguments: arguments.into(),
            },
        }
    }

    pub fn name(&self) -> &str {
        &self.function.name
    }

    // Whether the arguments are a whole call's; anything less never was a call.
    pub fn complete(&self) -> bool {
        complete_args(&self.function.arguments)
    }

    pub fn arguments_json(&self) -> serde_json::Result<Value> {
        serde_json::from_str(&self.function.arguments)
    }

    // The model's own "what I am about to do"; empty when it wrote none.
    pub fn intent(&self) -> Option<String> {
        self.arguments_json()
            .ok()
            .and_then(|v| v.get("intent").and_then(|i| i.as_str()).map(String::from))
    }
}

fn function_kind() -> String {
    "function".to_string()
}

// A call's arguments: empty, or one JSON object. A stream that stopped mid-arguments leaves neither, and no wire takes it.
pub(super) fn complete_args(args: &str) -> bool {
    let args = args.trim();
    args.is_empty() || serde_json::from_str::<Value>(args).is_ok_and(|v| v.is_object())
}

// One tool's manual.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolDef {
    #[serde(rename = "type", default = "function_kind")]
    pub kind: String,
    pub function: FunctionDef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

impl ToolDef {
    pub fn function(
        name: impl Into<String>,
        description: impl Into<String>,
        parameters: Value,
    ) -> Self {
        Self {
            kind: function_kind(),
            function: FunctionDef {
                name: name.into(),
                description: description.into(),
                parameters,
            },
        }
    }
}

// One request's bill.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub prompt: u64,
    pub completion: u64,
    pub cached: u64,
    pub cache_write: u64,
    pub reasoning: u64,
}

impl std::ops::AddAssign for Usage {
    fn add_assign(&mut self, rhs: Self) {
        self.prompt += rhs.prompt;
        self.completion += rhs.completion;
        self.cached += rhs.cached;
        self.cache_write += rhs.cache_write;
        self.reasoning += rhs.reasoning;
    }
}

// One complete reply, assembled from deltas.
#[derive(Debug, Clone, Default)]
pub struct AssistantMessage {
    pub content: String,
    pub calls: Vec<WireCall>,
    pub usage: Usage,
    pub reasoning: Option<String>,
    pub interrupted: bool,
}
