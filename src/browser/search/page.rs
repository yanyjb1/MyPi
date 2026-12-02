// Reading a results page: navigate, wait for its hits to paint, then tidy the DOM before it is read.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::provider::SearchProvider;
use crate::browser::driver::World;
use crate::browser::lifecycle;
use crate::browser::page::{Page, RENDER_WAIT};
use crate::browser::tabs;
use crate::platform::stop::Stop;

// How long a result page gets to paint its hits, and how often it is asked again.
const SETTLE: Duration = Duration::from_secs(20);
const SETTLE_POLL: Duration = Duration::from_millis(500);

// One result page: navigate, let it settle, then read the hits rather than a still-blank body.
pub(super) fn fetch(
    setup: &lifecycle::Setup,
    session: i64,
    url: &str,
    provider: &'static dyn SearchProvider,
    stop: &Arc<Stop>,
) -> Result<String> {
    tabs::with_search(setup, session, |page: &Page| {
        let _hook = page.end_on_stop(stop);
        page.navigate(url)?;
        let (html, results) = settled(page, provider, stop)?;
        if !results && !provider.normal(&html) {
            return Ok(html);
        }
        // A hidden result is still in the serialized DOM, so the page says which containers have no box and deletes them before the read.
        tidy_html(page, provider)
    })
}

// Wait until the page paints its results: one that paints them is read at once, and one that stays blank is read as it stands after the budget.
fn settled(
    page: &Page,
    provider: &'static dyn SearchProvider,
    stop: &Arc<Stop>,
) -> Result<(String, bool)> {
    let deadline = Instant::now() + SETTLE;
    loop {
        let html = page.wait(RENDER_WAIT, stop)?.0;
        if !provider.parse(&html).is_empty() {
            return Ok((html, true));
        }
        if !provider.normal(&html) || Instant::now() >= deadline {
            return Ok((html, false));
        }
        if !stop.pause(SETTLE_POLL) {
            return Ok((html, false));
        }
    }
}

// The page's DOM with the containers it draws nothing in deleted, so a hidden result does not read as a visible one.
fn tidy_html(page: &Page, provider: &'static dyn SearchProvider) -> Result<String> {
    let tidy = provider.tidy();
    if !tidy.is_empty() {
        let _ = page.eval(tidy, World::Isolated);
    }
    page.html()
}

// The page a cleared verification left behind, read where it stands rather than fetched again.
pub(super) fn resumed(
    setup: &lifecycle::Setup,
    session: i64,
    provider: &'static dyn SearchProvider,
    stop: &Arc<Stop>,
) -> Result<String> {
    tabs::with_search(setup, session, |page: &Page| {
        let _hook = page.end_on_stop(stop);
        tidy_html(page, provider)
    })
}
