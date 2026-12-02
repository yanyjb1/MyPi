// The results-page walk: pages 1..=N through the search tab, stopping at the first page that adds nothing new.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::hit::{Hit, dedup_key};
use super::page::{fetch, resumed};
use super::{ENGINES, pace, provider};
use crate::browser::lifecycle;
use crate::browser::{halt, verify};
use crate::platform::stop::Stop;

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

    Ok(super::output::render(name, fetched, &hits, cut))
}
