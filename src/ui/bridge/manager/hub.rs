// The sessions the bridge holds: each tab's connection to each conversation, and the conversations kept alive with no tab watching.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::ipc::endpoint::Endpoint;

use super::held::Held;

// The bridge's whole table: a tab's connection to each session, the connection that follows nothing, the sessions hosted to stay alive, and how many sockets each tab still holds open.
pub struct Hub {
    endpoint: Endpoint,
    held: Mutex<BTreeMap<(String, i64), Arc<Held>>>,
    hosted: Mutex<BTreeMap<i64, Arc<Held>>>,
    bare: Mutex<Option<Arc<Held>>>,
    tabs: Mutex<BTreeMap<String, usize>>,
}

impl Hub {
    pub fn new(endpoint: Endpoint) -> Hub {
        Hub {
            endpoint,
            held: Mutex::new(BTreeMap::new()),
            hosted: Mutex::new(BTreeMap::new()),
            bare: Mutex::new(None),
            tabs: Mutex::new(BTreeMap::new()),
        }
    }

    // The connection that follows nothing: questions naming no session use it, and it keeps the server up.
    pub fn bare(&self) -> Result<Arc<Held>, String> {
        let mut slot = self.bare.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = slot.as_ref()
            && !held.is_dead()
        {
            return Ok(Arc::clone(held));
        }
        let held = Arc::new(Held::open(&self.endpoint, None)?);
        read(&held, "bridge-bare".to_string())?;
        *slot = Some(Arc::clone(&held));
        Ok(held)
    }

    // One tab's connection to one conversation, opened the first time that tab asks for it.
    pub fn get(&self, tab: &str, session: i64) -> Result<Arc<Held>, String> {
        let mut table = self.held.lock().unwrap_or_else(|e| e.into_inner());
        let key = (tab.to_string(), session);
        if let Some(held) = table.get(&key)
            && !held.is_dead()
        {
            return Ok(Arc::clone(&held));
        }
        table.remove(&key);
        let held = Arc::new(Held::open(&self.endpoint, Some(session))?);
        read(&held, format!("bridge-{tab}-{session}"))?;
        table.insert(key, Arc::clone(&held));
        Ok(held)
    }

    // Follow a conversation from one tab: its own connection, so a writer that leaves frees the slot for another tab.
    pub fn watch(&self, tab: &str, session: i64) -> Result<Arc<Held>, String> {
        self.get(tab, session)
    }

    // Keep this session booked with nobody watching it: a connection of its own, not any tab's.
    pub fn host(&self, session: i64) -> Result<(), String> {
        let mut table = self.hosted.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = table.get(&session)
            && !held.is_dead()
        {
            return Ok(());
        }
        table.remove(&session);
        let held = Arc::new(Held::open(&self.endpoint, Some(session))?);
        read(&held, format!("bridge-host-{session}"))?;
        table.insert(session, held);
        Ok(())
    }

    // Give it back: the connection it kept goes.
    pub fn release(&self, session: i64) {
        let held = self
            .hosted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&session);
        if let Some(held) = held {
            held.close();
        }
    }

    // Every kept session, and whether a round is running in it now.
    pub fn kept(&self) -> Vec<(i64, bool)> {
        let table = self.hosted.lock().unwrap_or_else(|e| e.into_inner());
        table
            .iter()
            .filter(|(_, held)| !held.is_dead())
            .map(|(session, held)| (*session, held.busy()))
            .collect()
    }

    // A tab has opened one more socket; its connections live until its last socket goes.
    pub fn open_socket(&self, tab: &str) {
        let mut tabs = self.tabs.lock().unwrap_or_else(|e| e.into_inner());
        *tabs.entry(tab.to_string()).or_insert(0) += 1;
    }

    // A tab has closed one socket; its last one closes every connection it still holds, so a writer that left frees the slot at once.
    pub fn close_socket(&self, tab: &str) {
        let last = {
            let mut tabs = self.tabs.lock().unwrap_or_else(|e| e.into_inner());
            match tabs.get_mut(tab) {
                Some(count) if *count > 1 => {
                    *count -= 1;
                    false
                }
                Some(_) => {
                    tabs.remove(tab);
                    true
                }
                None => false,
            }
        };
        if last {
            let keys: Vec<(String, i64)> = {
                let table = self.held.lock().unwrap_or_else(|e| e.into_inner());
                table
                    .keys()
                    .filter(|(owner, _)| owner == tab)
                    .cloned()
                    .collect()
            };
            for key in keys {
                self.let_go(&key);
            }
        }
    }

    // Let one tab's conversation go: its stream goes back to the server.
    fn let_go(&self, key: &(String, i64)) {
        let held = self
            .held
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key);
        if let Some(held) = held {
            held.close();
        }
    }

    // Drop every tab's conversation whose connection died or that nobody has touched for a while.
    pub fn sweep(&self, idle: Duration) {
        let stale: Vec<(String, i64)> = {
            let table = self.held.lock().unwrap_or_else(|e| e.into_inner());
            table
                .iter()
                .filter(|(_, held)| held.is_dead() || held.is_stale(idle))
                .map(|(key, _)| key.clone())
                .collect()
        };
        for key in stale {
            self.let_go(&key);
        }
    }

    pub fn stop(&self) {
        let held: Vec<Arc<Held>> = {
            let mut table = self.held.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *table).into_values().collect()
        };
        for held in held {
            held.close();
        }
        let hosted: Vec<Arc<Held>> = {
            let mut table = self.hosted.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *table).into_values().collect()
        };
        for held in hosted {
            held.close();
        }
        if let Some(bare) = self.bare.lock().unwrap_or_else(|e| e.into_inner()).take() {
            bare.close();
        }
    }
}

// The read half every held conversation runs: it hands each frame to the question or the listeners waiting on it.
fn read(held: &Arc<Held>, name: String) -> Result<(), String> {
    let thread = Arc::clone(held);
    std::thread::Builder::new()
        .name(name)
        .spawn(move || thread.read())
        .map(|_| ())
        .map_err(|e| e.to_string())
}
