// DuckDuckGo's static HTML frontend: POST `q=...`, no JavaScript required.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::super::http;
use super::hit::TextHit;
use super::web;
use crate::platform::html as tree;
use crate::platform::stop::Stop;
use crate::platform::url::{decode_url, encode_query};

pub(super) const NAME: &str = "HTTP:duckduckgo";

const SEARCH: &str = "https://html.duckduckgo.com/html/";
const HOME: &str = "https://duckduckgo.com";
const NOT_A_RESULT: [&str; 1] = ["duckduckgo.com"];

pub(super) struct DuckDuckGo;

impl super::dispatch::Source for DuckDuckGo {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let body = format!("q={}", encode_query(query));
        let html = http::post_form(SEARCH, &body, "en-US,en;q=0.9", stop)?;
        let hits = parse(&html, limit);
        if hits.is_empty() && web::gated(&html) {
            return Err(anyhow!(web::GATE_ANSWER));
        }
        Ok(hits)
    }
}

fn parse(html: &str, limit: usize) -> Vec<TextHit> {
    let dom = tree::parse(html);
    let mut cards = Vec::new();
    dom.class_all(dom.root(), "result", &mut cards);
    let mut hits = Vec::new();
    for card in cards {
        if hits.len() >= limit {
            break;
        }
        let Some(anchor) = dom.first_class(card, &["result__a"]) else {
            continue;
        };
        let title = dom.text_of(anchor);
        if title.is_empty() {
            continue;
        }
        let Some(href) = dom.attr(anchor, "href") else {
            continue;
        };
        let Some(url) = unwrap_ddg(href).or_else(|| web::resolve(href, HOME, &NOT_A_RESULT)) else {
            continue;
        };
        let snippet = dom
            .first_class(card, &["result__snippet"])
            .map(|found| dom.text_of(found))
            .unwrap_or_default();
        hits.push(TextHit::new(&title, url, &snippet));
    }
    hits
}

// DuckDuckGo wraps organic links in `/l/?uddg=<encoded>`.
fn unwrap_ddg(href: &str) -> Option<String> {
    let (_, query) = href.split_once('?')?;
    let uddg = query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == "uddg").then_some(v)
    })?;
    let target = decode_url(uddg);
    target.starts_with("http").then_some(target)
}
