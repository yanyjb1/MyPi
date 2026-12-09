// Bing Images through a real browser tab: one settled results page, its cards read from their own JSON.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use serde_json::Value;

use crate::browser::driver::World;
use crate::browser::lifecycle;
use crate::browser::page::Page;
use crate::browser::tabs;
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

const SEARCH_URL: &str = "https://www.bing.com/images/search";
// How long the result grid gets to paint before the cards are read anyway.
const WAIT: Duration = Duration::from_secs(8);

// Each card is an `<a class="iusc">` whose `m` attribute is a small JSON record; the file and the page ride in it.
const SCRIPT: &str = "(() => { \
    const out = []; \
    for (const a of document.querySelectorAll('a.iusc')) { \
      const m = a.getAttribute('m'); \
      if (!m) continue; \
      try { const d = JSON.parse(m); \
        if (d.murl) out.push({murl: d.murl, purl: d.purl || '', t: d.t || d.desc || ''}); \
      } catch (e) {} \
    } \
    return JSON.stringify(out); })()";

// One picture as Bing's own card names it.
pub(crate) struct BingCard {
    pub image_url: String,
    pub source_url: String,
    pub caption: String,
}

// The first `limit` cards of one query, read from the search tab.
pub(crate) fn find_image(
    setup: &lifecycle::Setup,
    session: i64,
    query: &str,
    limit: usize,
    stop: &Arc<Stop>,
) -> Result<Vec<BingCard>> {
    let url = format!("{SEARCH_URL}?q={}&form=HDRSC2", encode_query(query));
    let raw = tabs::with_search(setup, session, |page: &Page| read(page, &url, stop))?;
    let cards: Vec<Value> = serde_json::from_str(&raw).unwrap_or_default();
    let mut out = Vec::new();
    for card in cards {
        if out.len() >= limit {
            break;
        }
        let image_url = card
            .get("murl")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if image_url.is_empty() {
            continue;
        }
        out.push(BingCard {
            image_url: image_url.to_string(),
            source_url: card
                .get("purl")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            caption: card
                .get("t")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
        });
    }
    Ok(out)
}

fn read(page: &Page, url: &str, stop: &Arc<Stop>) -> Result<String> {
    let _hook = page.end_on_stop(stop);
    page.navigate(url)?;
    // The cards are in the first HTML Bing sends; wait briefly for the grid to paint, then read once.
    const COUNT: &str = "document.querySelectorAll('a.iusc').length";
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        let drawn = page
            .eval(COUNT, World::Isolated)
            .ok()
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if drawn > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let value = page.eval(SCRIPT, World::Isolated)?;
    Ok(value.as_str().unwrap_or("[]").to_string())
}
