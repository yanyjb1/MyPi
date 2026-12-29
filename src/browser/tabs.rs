// The tab pool: one work tab per session, one call at a time, closed with its session.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, TryLockError};
use std::time::{Duration, Instant};

use super::driver::{Seat, Tab};
use super::halt;
use super::lifecycle;
use super::page::Page;

// A tab with no call on it closes after this long.
const IDLE: Duration = Duration::from_secs(30 * 60);

// A tab out of the pool: the browser it lives in, and the id that browser knows it by.
#[derive(Clone)]
struct Held {
    seat: Seat,
    tab: Tab,
    last_used: Instant,
}

// One key's lock, how many calls hold its tab, and the tabs taken out from under them: the last call to leave closes those.
struct Slot {
    gate: Arc<Mutex<()>>,
    generation: u64, // moved on when the session ends, so an earlier call registers nothing after it
    active: usize,
    retiring: Vec<Held>,
}

struct Pool {
    tabs: HashMap<i64, Held>,
    slots: HashMap<i64, Slot>, // never pruned: a second lock on one key lets two calls drive one tab
    launch: bool,              // the browser's own blank tab has been claimed
}

static POOL: Mutex<Option<Pool>> = Mutex::new(None);

fn ensure(pool: &mut Option<Pool>) -> &mut Pool {
    pool.get_or_insert_with(|| Pool {
        tabs: HashMap::new(),
        slots: HashMap::new(),
        launch: false,
    })
}

impl Pool {
    fn slot(&mut self, key: i64) -> (Arc<Mutex<()>>, u64) {
        let slot = self.slots.entry(key).or_insert_with(|| Slot {
            gate: Arc::new(Mutex::new(())),
            generation: 0,
            active: 0,
            retiring: Vec::new(),
        });
        (slot.gate.clone(), slot.generation)
    }

    fn generation(&self, key: i64) -> u64 {
        self.slots.get(&key).map_or(0, |slot| slot.generation)
    }

    // Take one key's tab out of the pool; a call still holding it is the one that closes it.
    fn retire(&mut self, key: i64) -> Option<Held> {
        let held = self.tabs.remove(&key)?;
        match self.slots.get_mut(&key) {
            Some(slot) if slot.active > 0 => {
                slot.retiring.push(held);
                None
            }
            _ => Some(held),
        }
    }

    // The session ended: its tab goes, and no call that started before may claim one afterwards.
    fn end(&mut self, key: i64) -> Option<Held> {
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.generation += 1;
        }
        self.retire(key)
    }
}

// One call's claim on a key: leaving is what closes a tab taken out of the pool meanwhile.
struct Active {
    key: i64,
}

impl Drop for Active {
    fn drop(&mut self) {
        let gone = {
            let mut guard = POOL.lock().unwrap_or_else(|e| e.into_inner());
            let mut gone = Vec::new();
            if let Some(pool) = guard.as_mut()
                && let Some(slot) = pool.slots.get_mut(&self.key)
            {
                slot.active = slot.active.saturating_sub(1);
                // The call held the tab until now, so its idle clock starts here.
                if let Some(held) = pool.tabs.get_mut(&self.key) {
                    held.last_used = Instant::now();
                }
                if slot.active == 0 {
                    gone = std::mem::take(&mut slot.retiring);
                }
            }
            gone
        };
        for held in gone {
            held.seat.shut(&held.tab.id);
        }
        lifecycle::touch();
    }
}

// The page is dropped before the claim, so its socket is down before the call counts as gone.
struct Lease {
    page: Page, // declared first, so it drops first and the socket closes before the claim releases
    _active: Active,
}

// One new tab: the browser's own launch tab the first time, a fresh target after, never one another session holds.
// Returns `(tab, already_navigated)` so callers skip a redundant navigation when the tab opened directly at `initial_url`.
fn claim(
    seat: Seat,
    freshly_launched: bool,
    initial_url: Option<&str>,
) -> anyhow::Result<(Tab, bool)> {
    let live = seat.tabs()?;
    let reused = {
        let mut guard = POOL.lock().unwrap_or_else(|e| e.into_inner());
        let pool = ensure(&mut guard);
        match pool.launch {
            true => None,
            false => {
                pool.launch = true;
                live.into_iter().find(|tab| {
                    !pool
                        .tabs
                        .values()
                        .any(|held| held.seat.port == seat.port && held.tab.id == tab.id)
                })
            }
        }
    };
    match reused {
        Some(tab) => Ok((tab, freshly_launched && initial_url.is_some())),
        None => {
            let tab = seat.open(initial_url.unwrap_or("about:blank"))?;
            Ok((tab, initial_url.is_some()))
        }
    }
}

// Register a tab and take it under one lock, so a session's end lands either before the tab exists or after this call holds it.
fn hold(key: i64, generation: u64, seat: Seat, tab: &Tab) -> bool {
    let mut guard = POOL.lock().unwrap_or_else(|e| e.into_inner());
    let Some(pool) = guard.as_mut() else {
        return false;
    };
    if pool.generation(key) != generation {
        return false;
    }
    let Some(slot) = pool.slots.get_mut(&key) else {
        return false;
    };
    pool.tabs.insert(
        key,
        Held {
            seat,
            tab: tab.clone(),
            last_used: Instant::now(),
        },
    );
    slot.active += 1;
    true
}

fn with_tab<T>(
    setup: &lifecycle::Setup,
    session: i64,
    initial_url: Option<&str>,
    mut f: impl FnMut(&Page, bool) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let key = session;
    let (gate, generation) = {
        let mut guard = POOL.lock().unwrap_or_else(|e| e.into_inner());
        ensure(&mut guard).slot(key)
    };
    let _serial = gate.lock().unwrap_or_else(|e| e.into_inner());
    if current(key) != generation {
        return Err(ended(session));
    }
    match attempt(setup, session, generation, initial_url, &mut f) {
        // A page that answered nothing is closed and replaced, so one held page costs a single call.
        Err(e) if halt::is_silent(&e) => {
            discard(key);
            attempt(setup, session, generation, initial_url, &mut f)
        }
        other => other,
    }
}

// One run on the key's tab; a tab that vanished from the browser is recreated rather than waited on.
fn attempt<T>(
    setup: &lifecycle::Setup,
    session: i64,
    generation: u64,
    initial_url: Option<&str>,
    f: &mut impl FnMut(&Page, bool) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let (seat, freshly_launched) = lifecycle::seat_of(setup, initial_url)?;
    let known = POOL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|pool| {
            pool.tabs
                .get(&session)
                .filter(|held| held.seat.port == seat.port)
                .map(|held| held.tab.clone())
        });
    let (tab, already_navigated) = match known {
        Some(tab) if seat.tabs()?.iter().any(|live| live.id == tab.id) => (tab, false),
        _ => claim(seat, freshly_launched, initial_url)?,
    };
    if !hold(session, generation, seat, &tab) {
        seat.shut(&tab.id);
        return Err(ended(session));
    }
    let active = Active { key: session };
    let page = match Page::open(seat, tab) {
        Ok(page) => page,
        Err(e) => {
            // A tab that never attached leaves the pool at once, so the next call starts from a fresh one.
            discard(session);
            return Err(e);
        }
    };
    let lease = Lease {
        _active: active,
        page,
    };
    f(&lease.page, already_navigated)
}

// A tab taken out of the pool and closed; a claim still holding it closes it on its way out.
fn discard(key: i64) {
    let gone = {
        let mut guard = POOL.lock().unwrap_or_else(|e| e.into_inner());
        let Some(pool) = guard.as_mut() else {
            return;
        };
        pool.retire(key)
    };
    if let Some(held) = gone {
        held.seat.shut(&held.tab.id);
    }
}

// The one error a call that arrived too late reads: its session ended before it reached a tab.
fn ended(session: i64) -> anyhow::Error {
    anyhow::anyhow!("session {session} ended before the call reached its tab")
}

pub(crate) fn with_work<T>(
    setup: &lifecycle::Setup,
    session: i64,
    mut f: impl FnMut(&Page) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    with_tab(setup, session, None, |page, _| f(page))
}

pub(crate) fn with_work_at<T>(
    setup: &lifecycle::Setup,
    session: i64,
    initial_url: Option<&str>,
    f: impl FnMut(&Page, bool) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    with_tab(setup, session, initial_url, f)
}

pub fn close_session(session: i64) {
    let closed: Vec<Held> = {
        let mut guard = POOL.lock().unwrap_or_else(|e| e.into_inner());
        let Some(pool) = guard.as_mut() else {
            return;
        };
        pool.end(session).into_iter().collect()
    };
    for held in closed {
        held.seat.shut(&held.tab.id);
    }
}

// Whether a call is on this key or queued for it: a reap may not take the tab out from under either.
fn busy(pool: &Pool, key: i64) -> bool {
    match pool.slots.get(&key) {
        Some(slot) => {
            slot.active > 0 || matches!(slot.gate.try_lock(), Err(TryLockError::WouldBlock))
        }
        None => false,
    }
}

// Close tabs no call has touched for `IDLE`; the session lives on, so its key stays claimable.
pub(crate) fn reap() {
    let now = Instant::now();
    let expired: Vec<Held> = {
        let mut guard = POOL.lock().unwrap_or_else(|e| e.into_inner());
        let Some(pool) = guard.as_mut() else {
            return;
        };
        let keys: Vec<i64> = pool
            .tabs
            .iter()
            .filter(|(key, held)| {
                !busy(pool, **key) && now.saturating_duration_since(held.last_used) >= IDLE
            })
            .map(|(key, _)| *key)
            .collect();
        let mut gone = Vec::new();
        for key in keys {
            if let Some(held) = pool.retire(key) {
                gone.push(held);
            }
        }
        gone
    };
    for held in expired {
        held.seat.shut(&held.tab.id);
    }
}

// The key's generation now; a pool that does not exist answers 0, the generation every call starts under.
fn current(key: i64) -> u64 {
    POOL.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map_or(0, |pool| pool.generation(key))
}

// Forget every tab: the browser they lived in is gone.
pub(crate) fn clear() {
    if let Some(pool) = POOL.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        pool.tabs.clear();
        pool.launch = false;
        for slot in pool.slots.values_mut() {
            slot.retiring.clear();
        }
    }
}
