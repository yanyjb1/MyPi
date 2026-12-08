// One session's handle: its request side, its tool side, and its stop flag.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::platform::stop::Stop;
use crate::server::agent::request::transport::link::Link;
use crate::server::agent::tools::contract::call::Cwd;
use crate::server::agent::tools::contract::env::Env;

use super::config::Config;
use super::mailbox::Mailbox;

pub(crate) struct Handle {
    pub id: i64,
    // The request side: the model it asks and the prefix every lap leads with.
    config: Mutex<Config>,
    // The tool side: this session's conditions, built once when it was booked.
    env: Mutex<Env>,
    // The one directory the tools and the change door share.
    cwd: Cwd,
    pub mailbox: Arc<Mailbox>,
    pub stop: Arc<Stop>,
    // This session's connection to its model host, kept across laps; an interrupt cuts it via `stop`.
    pub link: Arc<Link>,
    // The reserved words this session's request headers hold.
    pub headers: Arc<crate::server::agent::request::transport::headers::Session>,
    // This session's history: read once, appended as turns land.
    pub transcript: Arc<super::history::Transcript>,
    pub busy: AtomicBool,
    pub gone: AtomicBool,
    // One ring per turn that ended: whoever waits for a session to settle waits here.
    settled: (Mutex<u64>, Condvar),
    // The session's request archive row.
    meta: Option<i64>,
}

impl Handle {
    pub(crate) fn new(
        birth: super::book::Birth,
        env: Env,
        cwd: Cwd,
        transcript: Arc<super::history::Transcript>,
    ) -> Self {
        let config = Config::new(&birth);
        let stop = env.stop.clone();
        Self {
            id: birth.session,
            config: Mutex::new(config),
            cwd,
            stop: stop.clone(),
            env: Mutex::new(env),
            mailbox: Arc::new(Mailbox::new()),
            link: Link::new(stop),
            headers: crate::server::agent::request::transport::headers::Session::new(),
            transcript,
            busy: AtomicBool::new(false),
            gone: AtomicBool::new(false),
            settled: (Mutex::new(0), Condvar::new()),
            meta: birth.meta,
        }
    }

    // The request side, as it stands now.
    pub(crate) fn config(&self) -> Config {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn config_mut(&self) -> MutexGuard<'_, Config> {
        self.config.lock().unwrap_or_else(|e| e.into_inner())
    }

    // The tool side, as it stands now.
    pub(crate) fn env(&self) -> MutexGuard<'_, Env> {
        self.env.lock().unwrap_or_else(|e| e.into_inner())
    }

    // The turn is over: the flag drops, the idle waiters hear it, the scheduler wakes.
    pub(crate) fn mark_idle(&self) {
        self.busy.store(false, Ordering::Release);
        self.ring_settle();
        self.mailbox.notify();
    }

    // Wake whoever waits for a session to settle.
    pub(crate) fn ring_settle(&self) {
        let mut generation = self.settled.0.lock().unwrap_or_else(|e| e.into_inner());
        *generation += 1;
        self.settled.1.notify_all();
    }

    // Block until no turn runs on this session.
    pub(crate) fn wait_idle(&self) {
        let mut generation = self.settled.0.lock().unwrap_or_else(|e| e.into_inner());
        while self.busy.load(Ordering::Acquire) {
            generation = self
                .settled
                .1
                .wait(generation)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    // Wait at most `wait` for the session to settle.
    pub(crate) fn wait_idle_for(&self, wait: std::time::Duration) {
        let generation = self.settled.0.lock().unwrap_or_else(|e| e.into_inner());
        if self.busy.load(Ordering::Acquire) {
            let _ = self
                .settled
                .1
                .wait_timeout(generation, wait)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    // This session's history cache.
    pub(crate) fn transcript(&self) -> &Arc<super::history::Transcript> {
        &self.transcript
    }

    // The model the next request would use.
    pub(crate) fn model(&self) -> (String, String) {
        let config = self.config.lock().unwrap_or_else(|e| e.into_inner());
        (config.provider.clone(), config.model.clone())
    }

    // Where the tools stand now.
    pub(crate) fn cwd(&self) -> PathBuf {
        self.cwd.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    // Move the session's directory; the tools read it on their next call.
    pub(crate) fn chdir(&self, real: PathBuf) {
        *self.cwd.write().unwrap_or_else(|e| e.into_inner()) = real;
    }

    // The user stopped the turn: the flag goes up first, which shuts the open socket and ends a blocked read at once.
    pub(crate) fn interrupt(&self) {
        // The stop alone cuts the socket: the connection's blocked read wakes on it.
        self.stop.set();
    }

    pub(crate) fn meta(&self) -> Option<i64> {
        self.meta
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // The last holder lets the session go: the history cache and the tool side's reads are its big blocks, and a field drops only after this runs, so empty them and hand their pages back now, not at some later, unrelated trim.
        self.transcript.clear();
        self.env
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .lang
            .clear();
        crate::platform::mem::reclaim();
    }
}
