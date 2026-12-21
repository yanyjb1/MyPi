// The session's inbound: one wake queue, and one user slot the front end owns.

use std::collections::VecDeque;
use std::sync::Mutex;

// The one sentence a front end may leave in the slot.
#[derive(Debug, Clone)]
pub struct Letter {
    pub prefix: Option<String>,
    pub text: String,
    pub suffix: Option<String>,
}

struct Inner {
    wake: VecDeque<String>,
    send: Option<Letter>,
}

// The wake queue and the one user letter a front end may rewrite until it is taken.
pub struct Mailbox {
    inner: Mutex<Inner>,
}

impl Mailbox {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                wake: VecDeque::new(),
                send: None,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn push_wake(&self, text: String) {
        self.lock().wake.push_back(text);
    }

    // Overwrite the slot whole; a letter always carries a body.
    pub fn write(&self, letter: Letter) {
        self.lock().send = Some(letter);
    }

    // The front end takes its letter back.
    pub fn del(&self) {
        self.lock().send = None;
    }

    pub fn take_wake(&self) -> Option<String> {
        self.lock().wake.pop_front()
    }

    // One letter; taking the slot is clearing it.
    pub fn take(&self) -> Option<Letter> {
        self.lock().send.take()
    }
}

impl Default for Mailbox {
    fn default() -> Self {
        Self::new()
    }
}
