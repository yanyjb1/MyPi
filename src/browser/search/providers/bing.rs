// Bing's results page, as a browser sees it.

use super::super::hit::Hit;
use super::super::provider::SearchProvider;
use crate::browser::html::tree;
use crate::browser::url::percent_decode;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "bing";

pub(super) struct Bing;

const SEARCH_URL: &str = "https://www.bing.com/search";
// A real empty page, marked on the body tag only: the same wording lives in Bing's own script and stylesheet.
const NO_RESULTS: &str = "b_norr";

const SNIPPETS: [&str; 3] = ["b_lineclamp", "b_algoSlug", "b_caption"];
// Hidden results are still in the serialized DOM, so the containers with no box are deleted first.
const TIDY: &str = "(() => { let gone = 0; \
     for (const el of document.querySelectorAll('li.b_algo')) { \
       const style = getComputedStyle(el); \
       if (style.display === 'none' || style.visibility === 'hidden' || el.getClientRects().length === 0) { \
         el.remove(); gone += 1; }} \
     return gone; })()";

fn unwrap_tracking_href(href: &str) -> String {
    if let Some(pos) = href.find("&u=a1") {
        let enc = &href[pos + 5..];
        let end = enc.find('&').unwrap_or(enc.len());
        if let Some(bytes) = base64url_decode(&enc[..end])
            && let Ok(s) = String::from_utf8(bytes)
            && s.starts_with("http")
        {
            return s;
        }
        return href.to_string();
    }
    if let Some(pos) = href.find("&u=http") {
        let rest = &href[pos + 3..];
        let end = rest.find('&').unwrap_or(rest.len());
        return percent_decode(&rest[..end]);
    }
    href.to_string()
}

impl SearchProvider for Bing {
    fn name(&self) -> &'static str {
        NAME
    }

    fn page_url(&self, query: &str, page: u32) -> String {
        format!(
            "{SEARCH_URL}?q={}&first={}",
            encode_query(query),
            10 * page.saturating_sub(1) + 1
        )
    }

    fn parse(&self, html: &str) -> Vec<Hit> {
        let dom = tree::parse(html);
        let mut cards = Vec::new();
        dom.class_all(dom.root(), "b_algo", &mut cards);
        let mut hits = Vec::new();
        for card in cards {
            let Some(heading) = dom.find(card, "h2") else {
                continue;
            };
            let Some(anchor) = dom.find(heading, "a") else {
                continue;
            };
            let Some(href) = dom.attr(anchor, "href") else {
                continue;
            };
            let title = dom.text_of(heading);
            if title.is_empty() {
                continue;
            }
            let snippet = dom
                .first_class(card, &SNIPPETS)
                .map(|found| dom.text_of(found))
                .unwrap_or_default();
            hits.push(Hit::new(title, unwrap_tracking_href(href), snippet));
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
        "document.querySelectorAll('li.b_algo').length"
    }

    // The body's own mark is the only place this wording means a real empty page.
    fn barren(&self, html: &str) -> bool {
        let dom = tree::parse(html);
        dom.find(dom.root(), "body")
            .is_some_and(|body| dom.has_class(body, NO_RESULTS))
    }
}

fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for &c in s.trim_end_matches('=').as_bytes() {
        let value = match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a') as u32 + 26,
            b'0'..=b'9' => (c - b'0') as u32 + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}
