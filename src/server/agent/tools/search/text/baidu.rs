// Baidu's results page, read over plain HTTP: the cards the first response carries, when it is not a gate.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::super::http;
use super::hit::TextHit;
use super::web;
use crate::platform::html::{self as tree, Dom};
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "HTTP:baidu";

const HOME: &str = "https://www.baidu.com";
const SEARCH: &str = "https://www.baidu.com/s";
// The hosts a card's own address never points at: the engine's static files and its click tracker.
const NOT_A_RESULT: [&str; 2] = ["bdstatic.com", "bdurl.net"];
const SNIPPETS: [&str; 4] = [
    "c-abstract",
    "cos-line-clamp-2",
    "cos-line-clamp-3",
    "cos-line-clamp-1",
];

pub(super) struct Baidu;

impl super::dispatch::Source for Baidu {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let url = format!("{SEARCH}?wd={}&ie=utf-8&rn={limit}", encode_query(query));
        let html = http::page(&url, "zh-CN,zh;q=0.9", stop)?;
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
    dom.class_all(dom.root(), "c-container", &mut cards);
    let mut hits = Vec::new();
    for card in cards {
        if hits.len() >= limit {
            break;
        }
        let Some(heading) = dom.find(card, "h3") else {
            continue;
        };
        let title = dom.text_of(heading);
        if title.is_empty() {
            continue;
        }
        let Some(url) = destination(&dom, card) else {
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

// A card's destination: the address it carries in its own attribute, otherwise the anchor under its heading.
fn destination(dom: &Dom, card: usize) -> Option<String> {
    if let Some(direct) = dom.attr(card, "mu")
        && direct.starts_with("http")
    {
        return web::resolve(direct, HOME, &NOT_A_RESULT);
    }
    let heading = dom.find(card, "h3")?;
    let anchor = dom.find(heading, "a").or_else(|| dom.up(heading, "a"))?;
    web::resolve(dom.attr(anchor, "href")?, HOME, &NOT_A_RESULT)
}
