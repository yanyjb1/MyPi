// Google's results page, read over plain HTTP: the headings the first response carries, when it is not a gate.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::super::http;
use super::hit::TextHit;
use super::web;
use crate::platform::html::{self as tree, Dom};
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "HTTP:google";

const HOME: &str = "https://www.google.com";
const SEARCH: &str = "https://www.google.com/search";
// The hosts a heading's own address never points at: the engine's ad gateways and its static files.
const NOT_A_RESULT: [&str; 3] = [
    "googleadservices.com",
    "googlesyndication.com",
    "googleusercontent.com",
];
const SNIPPETS: [&str; 4] = ["VwiC3b", "IsZvec", "s3v9rd", "BNeawe"];

pub(super) struct Google;

impl super::dispatch::Source for Google {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let url = format!(
            "{SEARCH}?q={}&num={limit}&hl=en&gl=us&pws=0",
            encode_query(query)
        );
        let html = http::page(&url, "en-US,en;q=0.9", stop)?;
        let hits = parse(&html, limit);
        // An empty page is only believed when it holds no gate: a result that mentions a captcha is still a result.
        if hits.is_empty() && web::gated(&html) {
            return Err(anyhow!(web::GATE_ANSWER));
        }
        Ok(hits)
    }
}

fn parse(html: &str, limit: usize) -> Vec<TextHit> {
    let dom = tree::parse(html);
    let mut headings = Vec::new();
    dom.tags(dom.root(), "h3", &mut headings);
    let mut hits = Vec::new();
    for heading in headings {
        if hits.len() >= limit {
            break;
        }
        let anchor = dom
            .ancestors(heading)
            .skip(1)
            .find(|&at| dom.name(at) == Some("a"));
        let Some(anchor) = anchor else {
            continue;
        };
        let Some(url) = dom
            .attr(anchor, "href")
            .and_then(|href| web::resolve(href, HOME, &NOT_A_RESULT))
        else {
            continue;
        };
        let title = dom.text_of(heading);
        if title.is_empty() {
            continue;
        }
        hits.push(TextHit::new(&title, url, &snippet(&dom, heading)));
    }
    hits
}

// The snippet that belongs to one heading: the nearest ancestor holding one, so the answer stays inside this result.
fn snippet(dom: &Dom, heading: usize) -> String {
    for container in dom.ancestors(heading).skip(1).take(6) {
        if let Some(found) = dom.first_class(container, &SNIPPETS) {
            let text = dom.text_of(found);
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}
