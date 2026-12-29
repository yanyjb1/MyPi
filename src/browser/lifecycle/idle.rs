// The idle clock: when the browser has gone unused long enough, close it.

use std::sync::Mutex;
use std::time::Instant;

use super::state::STATE;
use crate::browser::run;
use crate::browser::tabs;

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

pub(crate) fn touch() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

pub(crate) fn sweep() {
    if run::active() > 0 {
        return;
    }
    let Some(last) = *LAST.lock().unwrap_or_else(|e| e.into_inner()) else {
        return;
    };
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(live) = guard.as_ref() else {
        return;
    };
    if last.elapsed() < live.idle {
        return;
    }
    drop(guard.take());
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
    tabs::clear();
}
