// Enter: a line leaves as a turn, a command, or a sentence in the mailbox.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::super::cue::FromInput;
use super::command::{self, Call, CommandMeta, Done};
use super::notice::Notice;
use super::queue::Outgoing;
use super::zone::InputZone;
use crate::ui::tui::zone::Frame;
use crate::ui::tui::zone::main::desk::Effect;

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
        } else if self.data.busy {
            self.enqueue(None, None, false, text);
        } else {
            self.send(None, None, false, text);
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
                prepare,
            } => {
                if self.data.busy {
                    self.enqueue(prefix, skill, prepare, text);
                } else {
                    self.send(prefix, skill, prepare, text);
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
                self.cues.push(FromInput::Cwd(self.data.cwd.clone()));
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
        self.cues.push(FromInput::Notice {
            level: notice.level(),
            text,
        });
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
            self.cues.push(FromInput::CompactStart);
        }
        if let Notice::Default(id) = &wait.notice
            && self.session.is_none()
        {
            self.model(id);
        }
        self.say(&wait.notice);
    }

    fn enqueue(
        &mut self,
        prefix: Option<String>,
        skill: Option<String>,
        prepare: bool,
        text: String,
    ) {
        self.take_line();
        let Some(session) = self.session else {
            return;
        };
        let msg = Outgoing {
            prefix,
            skill,
            text,
            prepare,
        };
        if let Some(letter) = self.queue.push(msg, session) {
            self.shared.mail.send(letter);
        }
        self.enter_armed = Some(Instant::now());
    }

    pub(super) fn dispatch_submit(
        &mut self,
        session: i64,
        prefix: Option<String>,
        skill: Option<String>,
        prepare: bool,
        text: String,
        effort: String,
    ) {
        self.in_flight = Some(text.clone());
        self.cues.push(FromInput::Echo {
            text: text.clone(),
            prefix: prefix.clone(),
            suffix: None,
        });
        let mut frame = json!({"session": session, "prefix": prefix, "skill": skill, "text": text});
        if prepare {
            frame["prepare"] = json!(true);
        }
        if !effort.is_empty() {
            frame["effort"] = json!(effort);
        }
        self.shared
            .mail
            .send(Frame::new("subscribe", "submit", frame));
        self.data.busy = true;
    }

    fn send(&mut self, prefix: Option<String>, skill: Option<String>, prepare: bool, text: String) {
        self.take_line();
        self.enter_armed = Some(Instant::now());
        let effort = self.data.effort.clone();
        let Some(session) = self.session else {
            self.in_flight = Some(text.clone());
            self.cues.push(FromInput::Echo {
                text: text.clone(),
                prefix: prefix.clone(),
                suffix: None,
            });
            self.pending_open = Some((prefix, skill, prepare, text, effort));
            self.shared.mail.send(self.data.opening());
            return;
        };
        self.dispatch_submit(session, prefix, skill, prepare, text, effort);
    }

    pub(super) fn refused(&mut self, content: &Value) {
        let reason = crate::ui::tui::lang::refused(self.data.lang, content)
            .unwrap_or_else(|| "the session is still in a turn".to_string());
        self.cues.push(FromInput::Retract(reason));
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

    // A queued line left the server's slot: the queue's head takes its place in the transcript, led and tailed as the server sent it.
    pub(super) fn opened(&mut self, prefix: Option<String>, suffix: Option<String>) {
        self.data.busy = true;
        let Some(session) = self.session else {
            return;
        };
        let (taken, letter) = self.queue.pop_front(session);
        if let Some(letter) = letter {
            self.shared.mail.send(letter);
        }
        if let Some(msg) = taken {
            self.cues.push(FromInput::Echo {
                text: msg.text,
                prefix: prefix.or(msg.prefix),
                suffix,
            });
        }
    }
}
