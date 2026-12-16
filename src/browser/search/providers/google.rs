// Google's results page, as a browser sees it.

use super::super::hit::Hit;
use super::super::provider::{SearchProvider, absolute, is_external};
use crate::platform::html::{self as tree, Dom};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "google";

pub(super) struct Google;

const HOME: &str = "https://www.google.com/";
const SEARCH_URL: &str = "https://www.google.com/search";
const SNIPPET_CLASSES: [&str; 4] = ["VwiC3b", "IsZvec", "s3v9rd", "BNeawe"];
// The two phrases a real, empty results page carries.
const EMPTY: [&str; 2] = ["did not match any documents", "No results found for"];
// Hidden results are still in the serialized DOM, so the containers with no box are deleted first.
const TIDY: &str = "(() => { let gone = 0; \
     for (const el of document.querySelectorAll('div.MjjYud, div.g')) { \
       const style = getComputedStyle(el); \
       if (style.display === 'none' || style.visibility === 'hidden' || el.getClientRects().length === 0) { \
         el.remove(); gone += 1; }} \
     return gone; })()";

// An anchor's href, when it can lead to a result: the engine's redirect shape or an external page. Nav links are dropped here, so a gate page full of policy links parses to nothing.
fn result_href(href: &str) -> Option<String> {
    let direct = absolute(href, HOME)?;
    let parsed = url::Url::parse(&direct).ok()?;
    let host = parsed.host_str().unwrap_or_default().to_lowercase();
    let on_google = host == "google.com" || host == "www.google.com";
    if on_google && matches!(parsed.path(), "/goto" | "/url") {
        let carries = parsed
            .query_pairs()
            .any(|(key, _)| key == "url" || key == "q");
        return carries.then_some(direct);
    }
    is_external(&direct, &["google.com"]).then_some(direct)
}

// The snippet that belongs to one heading: the nearest ancestor holding one, so the answer stays inside this result's own card.
fn snippet(dom: &Dom, heading: usize) -> String {
    for container in dom.ancestors(heading).skip(1).take(6) {
        if let Some(found) = dom.first_class(container, &SNIPPET_CLASSES) {
            let text = dom.text_of(found);
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}

impl SearchProvider for Google {
    fn name(&self) -> &'static str {
        NAME
    }

    fn page_url(&self, query: &str, page: u32) -> String {
        format!(
            "{SEARCH_URL}?q={}&num=10&hl=en&gl=us&udm=14&pws=0&start={}",
            encode_query(query),
            10 * page.saturating_sub(1)
        )
    }

    fn parse(&self, html: &str) -> Vec<Hit> {
        let dom = tree::parse(html);
        let mut headings = Vec::new();
        dom.tags(dom.root(), "h3", &mut headings);
        let mut hits = Vec::new();
        for heading in headings {
            let anchor = dom
                .ancestors(heading)
                .skip(1)
                .find(|&at| dom.name(at) == Some("a"));
            let Some(anchor) = anchor else {
                continue;
            };
            let Some(href) = dom.attr(anchor, "href").and_then(result_href) else {
                continue;
            };
            let title = dom.text_of(heading);
            if title.is_empty() {
                continue;
            }
            hits.push(Hit::new(title, href, snippet(&dom, heading)));
        }
        hits
    }

    fn tidy(&self) -> &'static str {
        TIDY
    }

    fn normal(&self, html: &str) -> bool {
        !self.parse(html).is_empty() || self.barren(html)
    }

    // The same basis this provider parses: one heading per result.
    fn count(&self) -> &'static str {
        "document.querySelectorAll('h3').length"
    }

    // A page with no hits says so in its own words; one that says nothing may still be painting.
    fn barren(&self, html: &str) -> bool {
        EMPTY.iter().any(|marker| html.contains(marker))
    }
}
