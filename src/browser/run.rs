// The outside of a call: limits on how many run at once, and the dispatch that names the op.

use std::sync::{Arc, Condvar, Mutex};

use anyhow::{Result, bail};

use super::lifecycle;
use super::ops;
use crate::browser::WebArgs;
use crate::platform::stop::Stop;
use crate::server::config::rules::Rules;

static ACTIVE: Mutex<usize> = Mutex::new(0);
static WAKE: Condvar = Condvar::new();

struct Permit;

impl Drop for Permit {
    fn drop(&mut self) {
        *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        WAKE.notify_one();
    }
}

// One operation's place in the queue; a stop wakes the queue, so a stopped call leaves at once.
fn permit(stop: &Arc<Stop>) -> Option<Permit> {
    // Notifying while holding the queue is what makes it race-free: a stop that registers a waiter still reaches it.
    let _hook = stop.on_stop(|| {
        let _queue = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        WAKE.notify_all();
    });
    let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    while *active >= 2 {
        if stop.is_stopped() {
            return None;
        }
        active = WAKE.wait(active).unwrap_or_else(|e| e.into_inner());
    }
    if stop.is_stopped() {
        return None;
    }
    *active += 1;
    Some(Permit)
}

// How many operations are in flight; the idle sweep leaves a busy browser alone.
pub(crate) fn active() -> usize {
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn run(
    setup: &lifecycle::Setup,
    args: &WebArgs,
    session: i64,
    rules: &Rules,
    stop: &Arc<Stop>,
) -> Result<String> {
    let Some(_permit) = permit(stop) else {
        bail!("the call was stopped before it started");
    };
    match args.op.as_str() {
        "read" => ops::read::run(setup, args, session, rules, stop),
        "open" => ops::open::run(setup, args, session, stop),
        "click" | "double_click" | "drag" | "fill" | "select" | "scroll" | "eval" => {
            ops::drive::run(setup, args, session, stop)
        }
        "screenshot" => ops::screenshot::run(setup, args, session, stop),
        other => {
            bail!(
                "unknown op {other:?}; read|open|click|double_click|drag|fill|select|scroll|eval|screenshot"
            )
        }
    }
}
