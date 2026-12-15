// The session's inbound: one wake queue, and one user slot the front end owns.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};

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
    cv: Condvar,
}

impl Mailbox {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                wake: VecDeque::new(),
                send: None,
            }),
            cv: Condvar::new(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn push_wake(&self, text: String) {
        self.lock().wake.push_back(text);
        self.cv.notify_all();
    }

    // Overwrite the slot whole; a letter always carries a body.
    pub fn write(&self, letter: Letter) {
        self.lock().send = Some(letter);
        self.cv.notify_all();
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

    // Park until the boxes are empty, the turn ends, or the session goes: a turn's end rings the same bell, so nothing here looks again.
    pub fn wait_free(&self, gone: &AtomicBool, busy: &AtomicBool) {
        let mut g = self.lock();
        while (!g.wake.is_empty() || g.send.is_some())
            && busy.load(Ordering::Acquire)
            && !gone.load(Ordering::Acquire)
        {
            g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    // Wait until either the queue or the slot has something, or the session is gone.
    pub fn wait_any(&self, gone: &AtomicBool) {
        let mut g = self.lock();
        while g.wake.is_empty() && g.send.is_none() && !gone.load(Ordering::Acquire) {
            g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    // Wake every parked waiter with the lock held: a waiter that already read its predicate is asleep by the time this lock is free, and one that has not locked yet sees the flag the caller stored before calling here.
    pub fn notify(&self) {
        let _held = self.lock();
        self.cv.notify_all();
    }
}

impl Default for Mailbox {
    fn default() -> Self {
        Self::new()
    }
}
