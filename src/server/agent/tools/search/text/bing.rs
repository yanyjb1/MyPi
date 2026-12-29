// Bing's results page, read over plain HTTP: the cards the first response already carries.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::super::http;
use super::hit::TextHit;
use super::web;
use crate::platform::html as tree;
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "HTTP:bing";

const SEARCH: &str = "https://www.bing.com/search";
const HOME: &str = "https://www.bing.com";
// The hosts a card's own address never points at: the engine's ad gateway.
const NOT_A_RESULT: [&str; 1] = ["bing.net"];
const SNIPPETS: [&str; 3] = ["b_lineclamp", "b_algoSlug", "b_caption"];
// How many cards are asked for beyond the wanted count, since a card without a destination is dropped.
const SPARE: usize = 10;

pub(super) struct Bing;

impl super::dispatch::Source for Bing {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let url = format!("{SEARCH}?q={}&count={}", encode_query(query), limit + SPARE);
        let html = http::page(&url, "en-US,en;q=0.9", stop)?;
        let hits = parse(&html, limit);
        // An empty page is only believed when it holds no gate: a result that mentions one is still a result.
        if hits.is_empty() && web::gated(&html) {
            return Err(anyhow!(web::GATE_ANSWER));
        }
        Ok(hits)
    }
}

fn parse(html: &str, limit: usize) -> Vec<TextHit> {
    let dom = tree::parse(html);
    let mut cards = Vec::new();
    dom.class_all(dom.root(), "b_algo", &mut cards);
    let mut hits = Vec::new();
    for card in cards {
        if hits.len() >= limit {
            break;
        }
        let Some(anchor) = dom.find(card, "h2").and_then(|at| dom.find(at, "a")) else {
            continue;
        };
        let title = dom.text_of(anchor);
        if title.is_empty() {
            continue;
        }
        let Some(url) = dom
            .attr(anchor, "href")
            .and_then(|href| web::resolve(href, HOME, &NOT_A_RESULT))
        else {
            continue;
        };
        let snippet = dom
            .first_class(card, &SNIPPETS)
            .map(|found| dom.text_of(found))
            .unwrap_or_default();
        hits.push(TextHit::new(&title, url, &snippet));
    }
    hits
}
