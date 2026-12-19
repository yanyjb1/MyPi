// The pending messages: sentences sent while a round was running, in order.

use std::collections::VecDeque;

use serde_json::json;

use crate::ui::tui::zone::Frame;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub prefix: Option<String>,
    pub skill: Option<String>,
    pub text: String,
    pub prepare: bool,
}

impl Outgoing {
    pub fn line(&self) -> String {
        if self.prepare {
            format!("/prepare {}", self.text)
        } else {
            match &self.skill {
                Some(skill) => format!("/skills {skill} {}", self.text),
                None => self.text.clone(),
            }
        }
    }

    fn letter(&self, session: i64) -> Frame {
        Frame::new(
            "post",
            "mailbox",
            json!({
                "session": session,
                "prefix": self.prefix,
                "skill": self.skill,
                "text": self.text,
                "prepare": self.prepare,
            }),
        )
    }
}

#[derive(Debug, Default)]
pub struct Queue {
    items: VecDeque<Outgoing>,
    in_slot: bool,
}

impl Queue {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn push(&mut self, msg: Outgoing, session: i64) -> Option<Frame> {
        self.items.push_back(msg);
        self.sync(session)
    }

    // Drop the head (taken by the loop or refused by the server) and mirror whatever is next.
    pub fn pop_front(&mut self, session: i64) -> (Option<Outgoing>, Option<Frame>) {
        let taken = self.items.pop_front();
        self.in_slot = false;
        let letter = self.sync(session);
        (taken, letter)
    }

    // `Alt+Up`: the newest sentence comes back to the editor; the head stays put.
    pub fn pop(&mut self, session: i64) -> (Option<Outgoing>, Option<Frame>) {
        let taken = self.items.pop_back();
        let letter = self.sync(session);
        (taken, letter)
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.in_slot = false;
    }

    fn sync(&mut self, session: i64) -> Option<Frame> {
        match self.items.front() {
            Some(head) if !self.in_slot => {
                self.in_slot = true;
                Some(head.letter(session))
            }
            Some(_) => None,
            None if self.in_slot => {
                self.in_slot = false;
                Some(Frame::new("post", "mailbox", json!({"session": session})))
            }
            None => None,
        }
    }
}
