// The process-wide browser: when it exists, the seat to reach it by, and how it ends.

use std::sync::Mutex;
use std::time::Duration;

use crate::browser::BrowserOptions;
use crate::browser::driver::Seat;
use crate::browser::process;
use crate::browser::tabs;

use super::{idle, timer};

// What the caller decided for this process's browser; the domain opens no configuration file.
#[derive(Debug)]
pub struct Setup {
    pub options: BrowserOptions,
}

pub(super) struct Live {
    browser: process::Browser,
    pub(super) idle: Duration,
}

pub(super) static STATE: Mutex<Option<Live>> = Mutex::new(None);

// The seat to talk through, launching the browser if there is none; also reports whether it was just launched.
pub(crate) fn seat_of(setup: &Setup, initial_url: Option<&str>) -> anyhow::Result<(Seat, bool)> {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(live) = guard.as_mut()
        && live.browser.alive()
    {
        return Ok((live.browser.seat(), false));
    }
    *guard = None;
    // A dead browser takes its tabs and its BiDi session with it.
    crate::browser::driver::bidi::forget();
    tabs::clear();
    let opts = &setup.options;
    let profile = process::profile_dir(opts);
    let browser = process::launch(opts, &profile, initial_url)?;
    let seat = browser.seat();
    *guard = Some(Live {
        browser,
        idle: opts.idle,
    });
    idle::touch();
    timer::start();
    #[cfg(unix)]
    super::signal::install();
    Ok((seat, true))
}

// Close the browser and forget every tab. Idempotent.
pub fn shutdown() {
    let dead = STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(dead);
    crate::browser::driver::bidi::forget();
    tabs::clear();
}
