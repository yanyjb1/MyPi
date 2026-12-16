// Baidu's results page, as a browser sees it.

use super::super::hit::Hit;
use super::super::provider::{SearchProvider, absolute};
use crate::platform::html::{self as tree, Dom};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "baidu";

pub(super) struct Baidu;

const HOME: &str = "https://www.baidu.com/";
const SEARCH_URL: &str = "https://www.baidu.com/s";
const SNIPPET_CLASSES: [&str; 4] = [
    "c-abstract",
    "cos-line-clamp-2",
    "cos-line-clamp-3",
    "cos-line-clamp-1",
];
// The phrases a real, empty results page carries.
const EMPTY: [&str; 3] = ["抱歉没有找到", "没有找到与", "很抱歉，没有找到"];
// Hidden results are still in the serialized DOM, so the containers with no box are deleted first.
const TIDY: &str = "(() => { let gone = 0; \
     for (const el of document.querySelectorAll('div.c-container')) { \
       const style = getComputedStyle(el); \
       if (style.display === 'none' || style.visibility === 'hidden' || el.getClientRects().length === 0) { \
         el.remove(); gone += 1; }} \
     return gone; })()";

// Card containers carry the destination in an attribute; organic results only have the engine's own redirect anchor.
fn card_href(dom: &Dom, card: usize) -> Option<String> {
    if let Some(direct) = dom.attr(card, "mu")
        && direct.starts_with("http")
    {
        return Some(direct.to_string());
    }
    let heading = dom.find(card, "h3")?;
    let anchor = dom.find(heading, "a").or_else(|| dom.up(heading, "a"));
    absolute(dom.attr(anchor?, "href")?, HOME)
}

impl SearchProvider for Baidu {
    fn name(&self) -> &'static str {
        NAME
    }

    fn page_url(&self, query: &str, page: u32) -> String {
        format!(
            "{SEARCH_URL}?wd={}&pn={}&ie=utf-8",
            encode_query(query),
            10 * page.saturating_sub(1)
        )
    }

    fn parse(&self, html: &str) -> Vec<Hit> {
        let dom = tree::parse(html);
        let mut cards = Vec::new();
        dom.class_all(dom.root(), "c-container", &mut cards);
        let mut hits = Vec::new();
        for card in cards {
            let Some(heading) = dom.find(card, "h3") else {
                continue;
            };
            let title = dom.text_of(heading);
            if title.is_empty() {
                continue;
            }
            let Some(url) = card_href(&dom, card) else {
                continue;
            };
            let snippet = dom
                .first_class(card, &SNIPPET_CLASSES)
                .map(|found| dom.text_of(found))
                .unwrap_or_default();
            hits.push(Hit::new(title, url, snippet));
        }
        hits
    }

    fn tidy(&self) -> &'static str {
        TIDY
    }

    fn normal(&self, html: &str) -> bool {
        !self.parse(html).is_empty() || self.barren(html)
    }

    // The same basis this provider parses: one card per result.
    fn count(&self) -> &'static str {
        "document.querySelectorAll('div.c-container').length"
    }

    fn barren(&self, html: &str) -> bool {
        EMPTY.iter().any(|marker| html.contains(marker))
    }
}
