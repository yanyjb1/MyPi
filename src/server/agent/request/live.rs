// The live line: what a watching front end hears while a request runs.

use std::sync::mpsc::Sender;

use crate::ipc::contract::Text;

use super::contract::ItemOk;
use super::message::Usage;

// One live moment, addressed to one session.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub session: i64,
    pub element: Element,
}

// The kinds that share one channel: the stream, a notice, a tool's state, a turn opening.
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Stream(Stream),
    Notice(Notice),
    Tool(ToolEvent),
    // The front end's slot became this turn; the api names the frames after it. `text` is the letter's own words, absent when the turn opened with no user block.
    Mailbox {
        turn: i64,
        text: Option<String>,
        prefix: Option<String>,
        suffix: Option<String>,
    },
    // A turn's structure: the id ranges its blocks occupy so far, in landing order, whether it is the compaction that rewrote the history, and whether the turn has ended. A receipt that has not ended names one batch of a turn still running.
    Structure {
        turn: i64,
        ranges: Vec<[i64; 2]>,
        compact: bool,
        closed: bool,
    },
}

// One piece of the reply as it arrives, or the end of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stream {
    Text {
        text: String,
        usage: Option<Usage>,
    },
    Thinking {
        text: String,
        usage: Option<Usage>,
    },
    // Tool arguments, fragment by fragment; the name is empty until the provider states it.
    Arguments {
        call_id: String,
        name: String,
        text: String,
        usage: Option<Usage>,
    },
    // One block ends here.
    Boundary,
    // One wake message: its own block, so each reminder keeps its own text.
    Wake(String),
}

impl Stream {
    pub fn text(text: impl Into<String>) -> Stream {
        Stream::Text {
            text: text.into(),
            usage: None,
        }
    }

    pub fn thinking(text: impl Into<String>) -> Stream {
        Stream::Thinking {
            text: text.into(),
            usage: None,
        }
    }

    pub fn arguments(
        call_id: impl Into<String>,
        name: impl Into<String>,
        text: impl Into<String>,
    ) -> Stream {
        Stream::Arguments {
            call_id: call_id.into(),
            name: name.into(),
            text: text.into(),
            usage: None,
        }
    }
}

// Something said to whoever is watching. Never stored, never part of a request.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub text: Text,
}

// One tool call's live moments. The loop fills these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolEvent {
    Start {
        call_id: String,
        name: String,
        args: String,
        intent: Option<String>,
    },
    Progress {
        call_id: String,
        text: String,
    },
    End {
        call_id: String,
        // One outcome per item the call's arguments named.
        items: Vec<ItemOk>,
        result: String,
        memo: Option<String>,
        duration_ms: u64,
        truncated: Option<Truncation>,
    },
}

// Size of the full text before the cut, not the part that stayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Truncation {
    pub lines: u64,
    pub bytes: u64,
}

// The sending end, bound to one session.
#[derive(Clone)]
pub struct Line {
    tx: Sender<Event>,
    session: i64,
}

impl Line {
    pub fn new(tx: Sender<Event>, session: i64) -> Self {
        Self { tx, session }
    }

    pub fn send(&self, element: Element) {
        let _ = self.tx.send(Event {
            session: self.session,
            element,
        });
    }

    pub fn stream(&self, piece: Stream) {
        self.send(Element::Stream(piece));
    }
}
