// What one command reads, and what it answers.

use crate::ui::tui::zone::Frame;

use super::super::super::desk::{Effect, Hire};
use super::super::ctx::Data;
use super::super::{ExitRequest, Notice};

// One command's input.
pub struct Call<'a> {
    // The text after the command name, trimmed.
    pub args: &'a str,

    // The session this front end follows; `None` = a draft.
    pub session: Option<i64>,

    // The row the command reads and, without a session, writes.
    pub data: &'a mut Data,
}

// One write: the letter as the command spelled it, and what to say once it lands.
pub struct Write {
    pub letter: Frame,
    // The input zone's own bookkeeping for this write, if it keeps any.
    pub effect: Option<Effect>,
    pub notice: Notice,
}

impl Write {
    // A write that leaves nothing for this zone to remember.
    pub fn new(letter: Frame, notice: Notice) -> Write {
        Write {
            letter,
            effect: None,
            notice,
        }
    }
}

// What one command answers.
pub enum Done {
    // One write, and what to say once it lands.
    Write(Write),

    // One message, carrying the context the command built. A skill is only named here; the server resolves it and puts its body in front.
    Submit {
        prefix: Option<String>,
        skill: Option<String>,
        text: String,
    },

    // Something only this front end does.
    Exit(ExitRequest),

    // One temp hand.
    Hire(Hire),

    // A refusal: one line for the history zone, and the box is cleared.
    Notice(Notice),

    // An argument is missing or unusable: the line stays in the box.
    Hold,
}
