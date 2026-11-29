// The tab pool: one target per session and kind, one call at a time, closed with its session.

use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::devtools::{Client, Target};
use super::lifecycle;
use super::page::{self, Page};

// A tab with no call on it closes after this long.
const IDLE: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum TabKind {
    Search,
    Work,
}

// One key's lock, how many calls hold its tab, and the targets taken out from under them: the last call to leave closes those.
struct Slot {
    gate: Arc<Mutex<()>>,
    generation: u64, // moved on when the session ends, so a call that started earlier registers nothing after it
    active: usize,
    retiring: Vec<String>,
}

struct Tab {
    target_id: String,
    last_used: Instant,
}

struct Pool {
    tabs: HashMap<(i64, TabKind), Tab>,
    slots: HashMap<(i64, TabKind), Slot>, // never pruned: a second lock on one key lets two calls drive one tab
    launch: bool,                         // the browser's own blank tab has been claimed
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
    fn slot(&mut self, key: (i64, TabKind)) -> (Arc<Mutex<()>>, u64) {
        let slot = self.slots.entry(key).or_insert_with(|| Slot {
            gate: Arc::new(Mutex::new(())),
            generation: 0,
            active: 0,
            retiring: Vec::new(),
        });
        (slot.gate.clone(), slot.generation)
    }

    fn generation(&self, key: (i64, TabKind)) -> u64 {
        self.slots.get(&key).map_or(0, |slot| slot.generation)
    }

    // Take one key's tab out of the pool; a call still holding it is the one that closes it.
    fn retire(&mut self, key: (i64, TabKind)) -> Option<String> {
        let tab = self.tabs.remove(&key)?;
        match self.slots.get_mut(&key) {
            Some(slot) if slot.active > 0 => {
                slot.retiring.push(tab.target_id);
                None
            }
            _ => Some(tab.target_id),
        }
    }

    // The session ended: its tab goes, and no call that started before may claim one for it afterwards.
    fn end(&mut self, key: (i64, TabKind)) -> Option<String> {
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.generation += 1;
        }
        self.retire(key)
    }
}

// One call's claim on a key: leaving is what closes a tab that was taken out of the pool meanwhile.
struct Active {
    key: (i64, TabKind),
}

impl Drop for Active {
    fn drop(&mut self) {
        let gone: Vec<String> = {
            let mut guard = POOL.lock();
            let mut gone = Vec::new();
            if let Some(pool) = guard.as_mut()
                && let Some(slot) = pool.slots.get_mut(&self.key)
            {
                slot.active = slot.active.saturating_sub(1);
                // The call was on the tab until now, so its idle clock starts here.
                if let Some(tab) = pool.tabs.get_mut(&self.key) {
                    tab.last_used = Instant::now();
                }
                if slot.active == 0 {
                    gone = std::mem::take(&mut slot.retiring);
                }
            }
            gone
        };
        close(&gone);
        lifecycle::touch();
    }
}

// Close targets that are already out of the pool.
fn close(ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let Some(port) = lifecycle::existing_port() else {
        return;
    };
    let client = Client::new(port);
    for id in ids {
        let _ = client.close_target(id);
    }
}

// The page is dropped before the claim, so the socket is down before the call is counted as gone.
struct Lease {
    page: Page, // declared first, so it drops first and the socket is down before the claim is released
    _active: Active,
}

// One new tab: the browser's own blank tab the first time, a fresh target after, never one another session holds.
fn claim(client: &Client, live: &[Target], owned: bool) -> anyhow::Result<Target> {
    let launched = {
        let mut guard = POOL.lock();
        let pool = ensure(&mut guard);
        if pool.launch || !owned {
            None
        } else {
            pool.launch = true;
            live.iter()
                .find(|target| {
                    target.kind == "page"
                        && target.url == "about:blank"
                        && !pool.tabs.values().any(|tab| tab.target_id == target.id)
                })
                .cloned()
        }
    };
    match launched {
        Some(target) => Ok(target),
        None => client.create_target("about:blank"),
    }
}

// Register a tab and take it under one lock, so a session's end lands either before the tab exists or after this call holds it.
fn hold(key: (i64, TabKind), generation: u64, target_id: &str) -> bool {
    let mut guard = POOL.lock();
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
        Tab {
            target_id: target_id.to_string(),
            last_used: Instant::now(),
        },
    );
    slot.active += 1;
    true
}

// The tab this key already holds, if the browser still lists it.
fn known(pool: &Option<Pool>, key: (i64, TabKind), live: &[Target]) -> Option<Target> {
    let wanted = pool.as_ref()?.tabs.get(&key)?.target_id.clone();
    live.iter().find(|target| target.id == wanted).cloned()
}

fn with_tab<T>(
    setup: &lifecycle::Setup,
    session: i64,
    kind: TabKind,
    f: impl FnOnce(&Page) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let key = (session, kind);
    let (gate, generation) = {
        let mut guard = POOL.lock();
        ensure(&mut guard).slot(key)
    };
    let _serial = gate.lock();
    let ended = || anyhow::anyhow!("session {session} ended before the call reached its tab");
    if current(key) != generation {
        return Err(ended());
    }

    let port = lifecycle::port(setup)?;
    let client = Client::new(port);
    let live = client.targets()?;

    let target = {
        let pool = POOL.lock();
        known(&pool, key, &live)
    };
    let target = match target {
        Some(target) => target,
        None => claim(&client, &live, lifecycle::owned())?,
    };
    // A tab claimed under a session that ended meanwhile belongs to nobody: it is closed here instead of entering the pool.
    if !hold(key, generation, &target.id) {
        let _ = client.close_target(&target.id);
        return Err(ended());
    }
    let active = Active { key };
    let page = page::connect(port, &target)?;
    let lease = Lease {
        _active: active,
        page,
    };
    f(&lease.page)
}

pub(crate) fn with_search<T>(
    setup: &lifecycle::Setup,
    session: i64,
    f: impl FnOnce(&Page) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    with_tab(setup, session, TabKind::Search, f)
}

pub(crate) fn with_work<T>(
    setup: &lifecycle::Setup,
    session: i64,
    f: impl FnOnce(&Page) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    with_tab(setup, session, TabKind::Work, f)
}

pub fn close_session(session: i64) {
    let closed: Vec<String> = {
        let mut guard = POOL.lock();
        let Some(pool) = guard.as_mut() else {
            return;
        };
        let mut closed = Vec::new();
        for kind in [TabKind::Search, TabKind::Work] {
            if let Some(id) = pool.end((session, kind)) {
                closed.push(id);
            }
        }
        closed
    };
    close(&closed);
}

// Whether a call is on this key or queued for it: a reap may not take the tab out from under either.
fn busy(pool: &Pool, key: (i64, TabKind)) -> bool {
    match pool.slots.get(&key) {
        Some(slot) => slot.active > 0 || slot.gate.try_lock().is_none(),
        None => false,
    }
}

// Close tabs that no call has touched for `IDLE`; the session lives on, so its key stays claimable.
pub(crate) fn reap() {
    let now = Instant::now();
    let expired: Vec<String> = {
        let mut guard = POOL.lock();
        let Some(pool) = guard.as_mut() else {
            return;
        };
        let keys: Vec<(i64, TabKind)> = pool
            .tabs
            .iter()
            .filter(|(key, tab)| {
                !busy(pool, **key) && now.saturating_duration_since(tab.last_used) >= IDLE
            })
            .map(|(key, _)| *key)
            .collect();
        let mut gone = Vec::new();
        for key in keys {
            if let Some(id) = pool.retire(key) {
                gone.push(id);
            }
        }
        gone
    };

    close(&expired);
}

// The key's generation now; a pool that does not exist answers 0, the generation every call starts under.
fn current(key: (i64, TabKind)) -> u64 {
    POOL.lock().as_ref().map_or(0, |pool| pool.generation(key))
}

// Forget every tab: the browser they lived in is gone.
pub(crate) fn clear() {
    if let Some(pool) = POOL.lock().as_mut() {
        pool.tabs.clear();
        pool.launch = false;
        for slot in pool.slots.values_mut() {
            slot.retiring.clear();
        }
    }
}
