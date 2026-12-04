// Reading a results page: navigate, wait for its hits to paint, then tidy the DOM before it is read.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::provider::SearchProvider;
use crate::browser::driver::World;
use crate::browser::lifecycle;
use crate::browser::page::Page;
use crate::browser::tabs;
use crate::platform::stop::Stop;

// How long a result page gets to paint its hits, and how often it is asked again.
const SETTLE: Duration = Duration::from_secs(20);
const SETTLE_POLL: Duration = Duration::from_millis(500);

// How long the count of hits must hold still before the page is called painted.
const STEADY: Duration = Duration::from_millis(1_500);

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
        settled(page, provider, stop)
    })
}

fn settled(
    page: &Page,
    provider: &'static dyn SearchProvider,
    stop: &Arc<Stop>,
) -> Result<String> {
    let deadline = Instant::now() + SETTLE;
    let mut count = drawn(page, provider)?;
    let mut still = Instant::now();
    loop {
        if Instant::now() >= deadline || !stop.pause(SETTLE_POLL) {
            return tidy_html(page, provider);
        }
        let now = drawn(page, provider)?;
        if now != count {
            count = now;
            still = Instant::now();
            continue;
        }
        if still.elapsed() >= STEADY {
            if count > 0 {
                return tidy_html(page, provider);
            }
            // Nothing drawn for a while: the page is empty, a gate, or still painting, and only its DOM tells which.
            let html = page.html()?;
            if !provider.normal(&html) {
                return Ok(html);
            }
            return tidy_html(page, provider);
        }
    }
}

fn drawn(page: &Page, provider: &'static dyn SearchProvider) -> Result<usize> {
    let value = page.eval(provider.count(), World::Isolated)?;
    Ok(value.as_u64().unwrap_or(0) as usize)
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
