// One provider per call: pages 1..=N through the search tab, stopping at the first page that adds nothing new.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};

use self::hit::{Hit, dedup_key};
use self::provider::SearchProvider;
use super::halt;
use super::lifecycle;
use super::page::{Page, RENDER_WAIT};
use super::{tabs, verify};
use crate::platform::stop::Stop;

mod hit;
mod pace;
mod provider;
mod providers;

// The engines, one list for the schema, the error text and the table.
pub(crate) const ENGINES: &[&str] = providers::NAMES;

// How long a result page gets to paint its hits, and how often it is asked again.
const SETTLE: Duration = Duration::from_secs(20);
const SETTLE_POLL: Duration = Duration::from_millis(500);

pub(crate) fn run(
    setup: &lifecycle::Setup,
    session: i64,
    query: &str,
    provider_name: &str,
    pages: u32,
    stop: &Arc<Stop>,
) -> Result<String> {
    let provider = provider::get(provider_name)
        .ok_or_else(|| anyhow!("unknown provider {provider_name:?}; {}", ENGINES.join("|")))?;
    let name = provider.name();

    let mut hits: Vec<Hit> = Vec::new();
    let mut seen = HashSet::new();
    let mut current = 1u32;
    let mut fetched = 0u32;
    // Why the walk ended: a stop hands over the pages already read, and every other reason reads as it always did.
    let mut cut = false;
    while current <= pages {
        if current > 1 && !pace::between_pages(stop) {
            cut = true;
            break;
        }
        let url = provider.page_url(query, current);
        // A stop interrupts the page in flight: this page is not read, the earlier ones stand.
        let mut html = match fetch(setup, session, &url, provider, stop) {
            Ok(html) => html,
            Err(e) if halt::is_stopped(&e) => {
                cut = true;
                break;
            }
            Err(e) => return Err(e),
        };
        // A gate hands the page to the human; once it clears, the recovered page is read where it stands, never navigated again.
        if !provider.normal(&html) {
            match verify::await_human(setup, session, stop, |html| provider.normal(html)) {
                Ok(()) => {}
                Err(_) if stop.is_stopped() => {
                    cut = true;
                    break;
                }
                Err(e) => return Err(anyhow!("{name}: {e}")),
            }
            html = resumed(setup, session, provider, stop)?;
        }
        let parsed = provider::settle(provider.parse(&html), stop);
        if parsed.is_empty() {
            break;
        }
        let mut fresh = 0usize;
        for hit in parsed {
            if seen.insert(dedup_key(&hit.url)) {
                hits.push(hit);
                fresh += 1;
            }
        }
        if fresh == 0 {
            break;
        }
        fetched += 1;
        current += 1;
    }

    Ok(render(name, fetched, &hits, cut))
}

// One result page: navigate, let it settle, then read the hits rather than a still-blank body.
fn fetch(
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

// The page's DOM with the containers it draws nothing in deleted, so a hidden result does not read as a visible one.
fn tidy_html(page: &Page, provider: &'static dyn SearchProvider) -> Result<String> {
    let tidy = provider.tidy();
    if !tidy.is_empty() {
        let _ = page.eval(tidy, super::driver::World::Isolated);
    }
    page.html()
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

// The page a cleared verification left behind, read where it stands rather than fetched again.
fn resumed(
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

fn render(name: &str, pages: u32, hits: &[Hit], cut: bool) -> String {
    let mut out = match pages {
        0 => format!("{name}: no results\n"),
        1 => format!("{name}: page 1, {} results\n", hits.len()),
        n => format!("{name}: pages 1-{n}, {} results\n", hits.len()),
    };
    if cut {
        out.push_str("the walk was cut short: the results below are the pages already read\n");
    }
    for (i, hit) in hits.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n   {}\n", i + 1, hit.title, hit.url));
        if !hit.snippet.is_empty() {
            out.push_str(&format!("   {}\n", hit.snippet));
        }
    }
    out
}
