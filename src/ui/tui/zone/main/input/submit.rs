// Enter: a line leaves as a turn, a command, or a sentence in the mailbox.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::command::{self, Call, CommandMeta, Done};
use super::notice::Notice;
use super::queue::Outgoing;
use super::zone::InputZone;
use crate::ui::tui::zone::main::desk::Effect;
use crate::ui::tui::zone::{Frame, Shout, name};

const ENTER_WINDOW: Duration = Duration::from_millis(600);

pub(super) struct Waiting {
    pub door: &'static str,
    pub notice: Notice,
}

impl InputZone {
    pub(super) fn enter(&mut self) -> bool {
        let text = self.editor.expanded_text();
        if text.trim().is_empty() {
            if self
                .enter_armed
                .take()
                .is_some_and(|at| at.elapsed() < ENTER_WINDOW)
                && let Some(session) = self.session
            {
                self.shared
                    .mail
                    .send(Frame::new("post", "interrupt", json!({"session": session})));
                return true;
            }
            return false;
        }
        if let Some((meta, args)) = command::split(&text) {
            self.run(meta, args);
        } else {
            let prefix = self.auto_prefix();
            if self.data.busy {
                self.enqueue(prefix, None, text);
            } else {
                self.send(prefix, None, text);
            }
        }
        true
    }

    fn run(&mut self, meta: &'static CommandMeta, args: &str) {
        let (was_model, was_cwd) = (self.data.address.clone(), self.data.cwd.clone());
        let mut call = Call {
            args,
            session: self.session,
            data: &mut self.data,
        };
        let done = (meta.run)(&mut call);
        let opens = matches!(done, Done::Submit { .. });
        match done {
            Done::Write(write) => self.wrote(write),
            Done::Submit {
                prefix,
                skill,
                text,
            } => {
                self.prepare_pending = false;
                if self.data.busy {
                    self.enqueue(prefix, skill, text);
                } else {
                    self.send(prefix, skill, text);
                }
            }
            Done::Exit(exit) => self.pending_exits.push(exit),
            Done::Hire(who) => self.pending_hire = Some(who),
            Done::Notice(notice) => self.say(&notice),
            Done::Hold => return,
        }
        if self.session.is_none() {
            if self.data.address != was_model
                && let Some(address) = self.data.address.clone()
            {
                self.model(&address);
            }
            if self.data.cwd != was_cwd {
                self.shouts.push(Shout::new(
                    name::CWD,
                    json!({"path": self.data.cwd, "temporary": false}),
                ));
            }
        }
        if !opens {
            self.take_line();
        }
    }

    fn take_line(&mut self) {
        self.history.push(self.editor.text());
        self.editor.clear();
        self.finished = true;
    }

    fn wrote(&mut self, write: command::Write) {
        match &write.effect {
            Some(Effect::Rename(name)) => {
                self.data.name = name.clone();
                if self.session.is_some() {
                    self.shared.palette.shift();
                }
            }
            Some(Effect::Switch(address)) => self.model(address),
            Some(Effect::Effort(effort)) => self.data.effort = effort.clone(),
            None => {}
        }
        self.shared.mail.send(write.letter.clone());
        match write.letter.name.as_str() {
            "default_model" => self.pending_notice.push_back(Waiting {
                door: "default_model",
                notice: write.notice,
            }),
            "compact" => self.pending_notice.push_back(Waiting {
                door: "compact",
                notice: write.notice,
            }),
            _ => self.say(&write.notice),
        }
        self.bump();
    }

    pub(super) fn say(&mut self, notice: &Notice) {
        let text = notice.text(self.data.lang);
        self.shouts.push(Shout::new(
            name::NOTICE,
            json!({"level": notice.level(), "text": text}),
        ));
    }

    pub(super) fn receipt(&mut self, door: &str, content: &Value) {
        let Some(at) = self.pending_notice.iter().position(|w| w.door == door) else {
            return;
        };
        let Some(wait) = self.pending_notice.remove(at) else {
            return;
        };
        if content.get("error").is_some() {
            self.say_refused(content);
            return;
        }
        if door == "compact" {
            self.shouts.push(Shout::new(name::COMPACT_START, json!({})));
        }
        if let Notice::Default(id) = &wait.notice
            && self.session.is_none()
        {
            self.model(id);
        }
        self.say(&wait.notice);
    }

    fn enqueue(&mut self, prefix: Option<String>, skill: Option<String>, text: String) {
        self.take_line();
        let Some(session) = self.session else {
            return;
        };
        let msg = Outgoing {
            prefix,
            skill,
            text,
        };
        if let Some(letter) = self.queue.push(msg, session) {
            self.shared.mail.send(letter);
        }
        self.shouts
            .push(Shout::new(name::QUEUE, json!({"count": self.queue.len()})));
        self.enter_armed = Some(Instant::now());
    }

    pub(super) fn dispatch_submit(
        &mut self,
        session: i64,
        prefix: Option<String>,
        skill: Option<String>,
        text: String,
        effort: String,
    ) {
        self.in_flight = Some(text.clone());
        self.shouts
            .push(Shout::new(name::ECHO, json!({"text": text})));
        let mut frame = json!({"session": session, "prefix": prefix, "skill": skill, "text": text});
        if !effort.is_empty() {
            frame["effort"] = json!(effort);
        }
        self.shared
            .mail
            .send(Frame::new("subscribe", "submit", frame));
        self.data.busy = true;
        self.shouts
            .push(Shout::new(name::BUSY, json!({"on": true})));
    }

    fn send(&mut self, prefix: Option<String>, skill: Option<String>, text: String) {
        self.take_line();
        self.enter_armed = Some(Instant::now());
        let effort = self.data.effort.clone();
        let Some(session) = self.session else {
            self.in_flight = Some(text.clone());
            self.shouts
                .push(Shout::new(name::ECHO, json!({"text": text})));
            self.pending_open = Some((prefix, skill, text, effort));
            self.shared.mail.send(self.data.opening());
            return;
        };
        self.dispatch_submit(session, prefix, skill, text, effort);
    }

    fn auto_prefix(&mut self) -> Option<String> {
        if !self.data.auto_prepare || !self.prepare_pending {
            return None;
        }
        self.prepare_pending = false;
        command::payload(&self.data.cwd, true)
    }

    pub(super) fn refused(&mut self, content: &Value) {
        let reason = crate::ui::tui::lang::refused(self.data.lang, content)
            .unwrap_or_else(|| "the session is still in a turn".to_string());
        self.shouts
            .push(Shout::new(name::RETRACT, json!({"reason": reason})));
        self.data.busy = false;
        if let Some(text) = self.in_flight.take() {
            self.prefill(&text);
        }
    }

    pub(super) fn say_refused(&mut self, content: &Value) {
        let reason = crate::ui::tui::lang::refused(self.data.lang, content)
            .unwrap_or_else(|| "the write was refused".to_string());
        self.say(&Notice::Refused(reason));
    }

    pub(super) fn mail_refused(&mut self, content: &Value) {
        let Some(session) = self.session else {
            return;
        };
        let (taken, letter) = self.queue.pop_front(session);
        if let Some(letter) = letter {
            self.shared.mail.send(letter);
        }
        if let Some(msg) = taken {
            self.prefill(&msg.line());
        }
        self.say_refused(content);
    }

    pub(super) fn opened(&mut self) {
        self.data.busy = true;
        self.shouts
            .push(Shout::new(name::BUSY, json!({"on": true})));
        let Some(session) = self.session else {
            return;
        };
        let (taken, letter) = self.queue.pop_front(session);
        if let Some(letter) = letter {
            self.shared.mail.send(letter);
        }
        self.shouts
            .push(Shout::new(name::QUEUE, json!({"count": self.queue.len()})));
        if let Some(msg) = taken {
            self.shouts.push(Shout::new(
                name::ECHO,
                json!({"text": msg.text, "prefix": msg.prefix}),
            ));
        }
    }
}
