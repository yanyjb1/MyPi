// One provider per call: pages 1..=N through the search tab, stopping at the first page that adds nothing new.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};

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

// How long a result page may take to paint its hits before the read gives up on it.
const RESULTS_WAIT: Duration = Duration::from_secs(20);
// How often the page is re-read while waiting for its hits to appear.
const RESULTS_POLL: Duration = Duration::from_millis(250);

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
        // A gate is a page whose result body is not there: hand it to the human and poll until the engine's own page is back.
        if !provider.normal(&html) {
            match verify::await_human(setup, session, stop, |html| provider.normal(html)) {
                Ok(()) => {}
                Err(_) if stop.is_stopped() => {
                    cut = true;
                    break;
                }
                Err(e) => return Err(anyhow!("{name}: {e}")),
            }
            html = match fetch(setup, session, &url, provider, stop) {
                Ok(html) => html,
                Err(e) if halt::is_stopped(&e) => {
                    cut = true;
                    break;
                }
                Err(e) => return Err(e),
            };
            if !provider.normal(&html) {
                bail!(
                    "{name}: the page is still a gate. Finish it in the browser window, then retry."
                );
            }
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
        page.wait(RENDER_WAIT, stop).map(|_| ())?;
        // A body can settle before its results are scripted in, so read the hits rather than quiet.
        let deadline = Instant::now() + RESULTS_WAIT;
        loop {
            let html = page.html()?;
            if !provider.parse(&html).is_empty() || provider.barren(&html) {
                break;
            }
            if Instant::now() >= deadline || !stop.pause(RESULTS_POLL) {
                break;
            }
        }
        let html = page.html()?;
        if !provider.normal(&html) {
            return Ok(html);
        }
        // A hidden result is still in the serialized DOM, so the page says which containers have no box and deletes them before the read.
        let tidy = provider.tidy();
        if !tidy.is_empty() {
            let _ = page.eval(tidy, super::driver::World::Isolated);
        }
        page.html()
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
