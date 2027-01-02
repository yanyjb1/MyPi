// The turn driver: opening rounds, running the turn thread, and draining queued mail or wakes.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use anyhow::{Result, bail};

use super::book::{Inner, Message};
use super::handle::Handle;
use super::mailbox::Letter;
use crate::server::agent::contract::live::{Element, Stream};
use crate::server::agent::r#loop::pen;
use crate::server::agent::r#loop::turn;
use crate::server::agent::r#loop::turn::cycle::Mode;
use crate::server::agent::tools::contract::view::Source;

// Start a turn if the session is idle and mail or a wake is waiting.
pub(crate) fn kick(inner: &Arc<Inner>, handle: &Arc<Handle>) {
    if handle.gone.load(Ordering::Acquire) || handle.busy.load(Ordering::Acquire) {
        return;
    }
    let Some(next) = next_start(handle) else {
        return;
    };
    let queued = next.queued();
    let start = next.start();
    if let Err(e) = start_turn(inner, handle, start, queued) {
        crate::platform::log::error(
            "loop",
            format!("session {}: queued mail did not start: {e:#}", handle.id),
        );
        next.requeue(handle);
    }
}

pub(crate) fn start_turn(
    inner: &Arc<Inner>,
    handle: &Arc<Handle>,
    start: pen::turn::Start,
    queued: bool,
) -> Result<i64> {
    if handle
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        bail!("session {} is already in a turn", handle.id);
    }
    if handle.gone.load(Ordering::Acquire) {
        handle.mark_idle();
        bail!("session {} is gone", handle.id);
    }
    let first = handle.transcript().blank();
    let (turn, mode) = match open_turn(inner, handle, start, queued) {
        Ok(pair) => pair,
        Err(e) => {
            handle.mark_idle();
            return Err(e);
        }
    };
    let inner = inner.clone();
    let thread_handle = handle.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("turn-{}", thread_handle.id))
        .spawn(move || {
            // The handle goes back to idle however this thread ends, a panic included.
            let mut guard = TurnGuard {
                inner: inner.clone(),
                handle: thread_handle.clone(),
                pending_close: None,
            };
            let mut current = turn;
            let mut mode = mode;
            let mut first_turn = first;
            loop {
                let mut last_prompt = None;
                let outcome = turn::cycle::run(
                    &inner,
                    &thread_handle,
                    current,
                    mode.clone(),
                    first_turn,
                    &mut guard.pending_close,
                    &mut last_prompt,
                );
                first_turn = false;
                let next = match outcome {
                    Ok(turn::Stop::User) => next_start(&thread_handle)
                        .filter(|_| !thread_handle.gone.load(Ordering::Acquire))
                        .map(|n| (n.start(), n.queued())),
                    Ok(_) if should_auto_compact(&inner, &thread_handle, last_prompt) => {
                        let compact = Message::Compact {
                            retention: None,
                            focus: None,
                        };
                        Some((start_of(&thread_handle, compact), false))
                    }
                    Ok(_) => None,
                    Err(e) => {
                        crate::platform::log::error(
                            "loop",
                            format!("session {}: turn {current} died: {e:#}", thread_handle.id),
                        );
                        None
                    }
                };
                let Some((start, queued)) = next else {
                    break;
                };
                if let Some(el) = guard.pending_close.take() {
                    inner.emit(thread_handle.id, el);
                }
                match open_turn(&inner, &thread_handle, start, queued) {
                    Ok((next_turn, next_mode)) => {
                        current = next_turn;
                        mode = next_mode;
                    }
                    Err(e) => {
                        crate::platform::log::error(
                            "loop",
                            format!(
                                "session {}: next turn did not open: {e:#}",
                                thread_handle.id
                            ),
                        );
                        break;
                    }
                }
            }
        });
    if let Err(e) = spawned {
        handle.mark_idle();
        return Err(e.into());
    }
    Ok(turn)
}

// One message as the turn it opens. A compaction's opening block is the instruction itself: one rendering, stored as the record and sent as the request's last message.
pub(crate) fn start_of(handle: &Handle, msg: Message) -> pen::turn::Start {
    match msg {
        Message::Submit {
            prefix,
            text,
            suffix,
        } => pen::turn::Start::User {
            prefix,
            text,
            suffix,
        },
        Message::Compact { retention, focus } => {
            let template = handle.config().compact;
            let instruction = crate::server::agent::request::compact::render_instruction(
                &template,
                focus.as_deref().unwrap_or(""),
            );
            pen::turn::Start::Compact {
                retention,
                instruction,
            }
        }
    }
}

fn open_turn(
    inner: &Inner,
    handle: &Handle,
    start: pen::turn::Start,
    queued: bool,
) -> Result<(i64, Mode)> {
    let wake = match &start {
        pen::turn::Start::Wake { text } => Some(text.clone()),
        _ => None,
    };
    let (user, prefix, suffix) = match &start {
        pen::turn::Start::User {
            text,
            prefix,
            suffix,
        } => (Some(text.clone()), prefix.clone(), suffix.clone()),
        _ => (None, None, None),
    };
    handle.stop.reset();
    let mode = mode_of(&start);
    let cwd = handle.cwd();
    let model = Some(handle.model());
    let (turn, opening) = pen::turn::open(&inner.writer, handle.id, start, &cwd, model)?;
    if let Some((block_id, opening)) = opening {
        handle.transcript().append_user(turn, block_id, opening);
    }
    handle.transcript().started();
    if queued {
        inner.emit(
            handle.id,
            Element::Mailbox {
                turn,
                text: user,
                prefix,
                suffix,
            },
        );
    }
    if let Some(text) = wake {
        inner.emit(handle.id, Element::Stream(Stream::Wake(text)));
    }
    Ok((turn, mode))
}

fn should_auto_compact(inner: &Inner, handle: &Handle, last_prompt: Option<u64>) -> bool {
    !handle.gone.load(Ordering::Acquire)
        && inner.source.child(handle.id).is_none()
        && handle
            .config()
            .auto_compact
            .zip(last_prompt)
            .is_some_and(|(limit, used)| used > limit)
}

// A turn thread's share of the handle: the one exit that turns it back to idle, emits its closing receipt, and starts any waiting mail.
struct TurnGuard {
    inner: Arc<Inner>,
    handle: Arc<Handle>,
    pending_close: Option<Element>,
}

impl Drop for TurnGuard {
    fn drop(&mut self) {
        self.handle.stop.reset();
        self.handle.mark_idle();
        if let Some(el) = self.pending_close.take() {
            self.inner.emit(self.handle.id, el);
        }
        kick(&self.inner, &self.handle);
    }
}

fn mode_of(start: &pen::turn::Start) -> Mode {
    match start {
        pen::turn::Start::Compact {
            retention,
            instruction,
            ..
        } => Mode::Compact {
            retention: *retention,
            instruction: instruction.clone(),
        },
        _ => Mode::Normal,
    }
}

// What the scheduler takes next: a wake text, or the front end's one letter.
enum Next {
    Wake(String),
    Send(Letter),
}

impl Next {
    // `true` = this came from the front end's slot.
    fn queued(&self) -> bool {
        matches!(self, Next::Send(_))
    }

    fn start(&self) -> pen::turn::Start {
        match self {
            Next::Wake(text) => pen::turn::Start::Wake { text: text.clone() },
            Next::Send(letter) => pen::turn::Start::User {
                prefix: letter.prefix.clone(),
                text: letter.text.clone(),
                suffix: letter.suffix.clone(),
            },
        }
    }

    fn requeue(&self, handle: &Handle) {
        match self {
            Next::Wake(text) => handle.mailbox.push_wake(text.clone()),
            Next::Send(letter) => handle.mailbox.write(letter.clone()),
        }
    }
}

fn next_start(handle: &Handle) -> Option<Next> {
    if let Some(text) = handle.mailbox.take_wake() {
        return Some(Next::Wake(text));
    }
    handle.mailbox.take().map(Next::Send)
}
