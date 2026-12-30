// Shared data contracts between loop, request, and tools.

pub mod live;
pub mod message;
pub mod types;

pub use live::{Element, Event, Line, Notice, Stream, ToolEvent, Truncation};
pub use message::{
    AssistantMessage, ImagePart, Message, OutboundCall, ToolDef, Usage, WireCall, WireMessage,
};
pub use types::{
    Artifact, Block, BlockSink, Borrow, History, ItemOk, Kind, Piece, Reference, Retention, Spill,
    Stop, ToolCall, ToolResult, Transport, TurnView,
};
