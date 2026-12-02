// The process-wide browser: when it exists, the seat to reach it by, and how it ends.

use parking_lot::Mutex;
use std::time::Duration;

use crate::browser::driver::Seat;
use crate::browser::process;
use crate::browser::tabs;
use crate::server::config::BrowserOptions;

use super::{idle, timer};

// What the caller decided for this process's browser; the domain opens no configuration file.
#[derive(Debug)]
pub struct Setup {
    pub options: BrowserOptions,
    pub bring_to_front: bool,
}

pub(super) struct Live {
    browser: process::Browser,
    pub(super) idle: Duration,
    bring_to_front: bool,
}

pub(super) static STATE: Mutex<Option<Live>> = Mutex::new(None);

// The seat to talk through, launching the browser if there is none.
pub(crate) fn seat_of(setup: &Setup) -> anyhow::Result<Seat> {
    let mut guard = STATE.lock();
    if let Some(live) = guard.as_mut()
        && live.browser.alive()
    {
        return Ok(live.browser.seat());
    }
    *guard = None;
    // A dead browser takes its tabs and its BiDi session with it.
    crate::browser::driver::bidi::forget();
    tabs::clear();
    let opts = &setup.options;
    let profile = process::profile_dir(opts);
    let browser = process::launch(opts, &profile)?;
    let seat = browser.seat();
    *guard = Some(Live {
        browser,
        idle: opts.idle,
        bring_to_front: setup.bring_to_front,
    });
    idle::touch();
    timer::start();
    #[cfg(unix)]
    super::signal::install();
    Ok(seat)
}

// Whether a verification challenge should raise the window.
pub(crate) fn bring_to_front() -> bool {
    STATE
        .lock()
        .as_ref()
        .is_some_and(|live| live.bring_to_front)
}

// Close the browser and forget every tab. Idempotent.
pub fn shutdown() {
    let dead = STATE.lock().take();
    drop(dead);
    crate::browser::driver::bidi::forget();
    tabs::clear();
}
