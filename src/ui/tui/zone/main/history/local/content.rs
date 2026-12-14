// One block row, decoded; and the pairing of a tool exchange.

use serde_json::Value;

use super::super::Val;

// What a block is. The wire's `kind` field, in this front end's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    User,
    Wake,
    Assistant,
    Reasoning,
    ToolRequest,
    ToolResult,
}

impl Kind {
    fn of(raw: &str) -> Option<Kind> {
        Some(match raw {
            "user" => Kind::User,
            "wake" => Kind::Wake,
            "assistant" => Kind::Assistant,
            "reasoning" => Kind::Reasoning,
            "tool_request" => Kind::ToolRequest,
            "tool_result" => Kind::ToolResult,
            _ => return None,
        })
    }
}

// What one item of a call answered: its own outcome, and its failure text when it failed.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemOk {
    pub ok: bool,
    pub error: Option<String>,
}

impl ItemOk {
    // One entry; a missing flag reads as failed, which is the safe direction.
    fn of(value: &Value) -> ItemOk {
        ItemOk {
            ok: value.bool("ok"),
            error: value.opt_str("error").map(str::to_string),
        }
    }
}

// The outcomes a relayed result carries: one entry per item the call named.
pub fn items_of(value: &Value) -> Option<Vec<ItemOk>> {
    let list = value.as_array()?;
    Some(list.iter().map(ItemOk::of).collect())
}

// One block row, every column this front end draws from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    pub id: i64,
    pub kind: Kind,
    pub content: Option<String>,
    pub text: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub name: Option<String>,
    pub args: Option<String>,
    pub intent: Option<String>,
    pub call_id: Option<String>,
    // One entry per item a call named; `None` while it runs.
    pub ok: Option<Vec<ItemOk>>,
    pub result: Option<String>,
    pub memo: Option<String>,
    pub duration_ms: i64,
    pub truncated: Option<Truncation>,
}

// How much a live result left behind when it was cut: the full text, not the part kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Truncation {
    pub lines: u64,
    pub bytes: u64,
}

impl Truncation {
    // The relay's `{lines, bytes}` object, when this frame carries one.
    pub fn of(value: Option<&Value>) -> Option<Truncation> {
        let value = value?;
        Some(Truncation {
            lines: value.u64("lines")?,
            bytes: value.u64("bytes")?,
        })
    }
}

impl Block {
    pub fn body(&self) -> &str {
        self.content
            .as_deref()
            .or(self.text.as_deref())
            .unwrap_or_default()
    }

    // A one-line block of this kind: its text arrives whole.
    pub fn line(kind: Kind, text: &str) -> Block {
        let mut block = Block::blank(kind, None);
        block.text = Some(text.to_string());
        block
    }

    // A block whose text grows by appends.
    pub fn stream(kind: Kind) -> Block {
        Block::line(kind, "")
    }

    // A block the stream is still building: no slot yet, no upstream id yet.
    pub fn blank(kind: Kind, call_id: Option<&str>) -> Block {
        Block {
            kind,
            call_id: call_id.map(str::to_string),
            ..Block::default()
        }
    }
    // Decode one row. An unknown `type` is a row this front end cannot draw.
    pub fn of(row: &Value) -> Option<Block> {
        let s = |key: &str| row.opt_str(key).map(str::to_string);
        Some(Block {
            id: row.i64("id")?,
            kind: Kind::of(row.opt_str("kind")?)?,
            content: s("content"),
            text: s("text"),
            prefix: s("prefix"),
            suffix: s("suffix"),
            name: s("name"),
            args: s("args"),
            intent: s("intent"),
            call_id: s("call_id"),
            ok: row.get("ok").and_then(items_of),
            result: s("result"),
            memo: s("memo"),
            duration_ms: row.i64("duration_ms").unwrap_or(0),
            truncated: None,
        })
    }
}
