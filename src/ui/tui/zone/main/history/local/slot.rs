// One slot of the transcript: a number, and what sits on it.

use super::super::product::Product;
use super::content::Block;

// How loud one of this front end's own lines is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    // The wire's word for a level; both spellings the relay uses read the same.
    pub fn of(raw: &str) -> Level {
        match raw {
            "error" => Level::Error,
            "warn" | "warning" => Level::Warn,
            _ => Level::Info,
        }
    }
}

// How long a line of this front end's own stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Life {
    // Dies when the next lasting thing lands.
    Short,
    // Stays for the rest of the conversation.
    Long,
}

// One block's content and the product derived from it at the current width.
pub struct Held {
    pub block: Block,
    pub product: Option<Product>,
    // Admission order: the oldest content leaves first.
    pub at: u64,
}

// What one slot holds.
pub enum SlotKind {
    // One block; `id: None` = its content is streaming and upstream has not numbered it yet.
    Block {
        id: Option<i64>,
        held: Option<Box<Held>>,
    },
    // A line this front end says. It stays here and never goes upstream.
    Notice {
        text: String,
        level: Level,
        life: Life,
    },
    // A dead slot: it keeps its number, draws nothing, and takes no budget.
    Next,
}

impl SlotKind {
    // The content this slot holds, when it holds any.
    pub fn held(&self) -> Option<&Held> {
        match self {
            SlotKind::Block {
                held: Some(held), ..
            } => Some(held),
            _ => None,
        }
    }

    pub fn held_mut(&mut self) -> Option<&mut Held> {
        match self {
            SlotKind::Block {
                held: Some(held), ..
            } => Some(held),
            _ => None,
        }
    }

    // An id-less block with content: the round still streaming.
    pub fn running(&self) -> bool {
        matches!(
            self,
            SlotKind::Block {
                id: None,
                held: Some(_)
            }
        )
    }

    // The upstream id this slot's block carries, once it has one.
    pub fn id(&self) -> Option<i64> {
        match self {
            SlotKind::Block { id, .. } => *id,
            _ => None,
        }
    }
}
