// The process-wide browser: when it exists, and how it ends.

mod idle;
#[cfg(unix)]
mod signal;
mod timer;

pub(crate) use idle::touch;

use parking_lot::Mutex;
use std::time::Duration;

use super::driver::Seat;
use super::process;
use super::tabs;
use crate::server::config::BrowserOptions;

// What the caller decided for this process's browser; the domain opens no configuration file.
#[derive(Debug)]
pub struct Setup {
    pub options: BrowserOptions,
    pub bring_to_front: bool,
}

struct Live {
    browser: super::process::Browser,
    idle: Duration,
    bring_to_front: bool,
}

static STATE: Mutex<Option<Live>> = Mutex::new(None);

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
    super::driver::bidi::forget();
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
    signal::install();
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
    super::driver::bidi::forget();
    tabs::clear();
}
