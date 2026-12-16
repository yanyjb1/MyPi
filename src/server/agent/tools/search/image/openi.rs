// NLM Open-i pictures: the captioned figures inside open-access biomedical papers.

use std::time::Duration;

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::{ImageHit, overscan};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:openi";

const HOST: &str = "https://openi.nlm.nih.gov";
const SEARCH: &str = "https://openi.nlm.nih.gov/api/search";
// How many times one query is asked before the endpoint's random error page is believed.
const ATTEMPTS: u32 = 3;
// The gap before a retry, because the endpoint answers a burst with an error page rather than JSON.
const RESPITE: Duration = Duration::from_secs(2);

pub(super) struct OpenI;

impl super::dispatch::Source for OpenI {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = overscan(limit, 50);
        let url = format!(
            "{SEARCH}?query={}&it=x&m=1&n={want}&coll=pmc",
            encode_query(query)
        );
        let json = fetch(&url, ctx)?;
        let mut hits = Vec::new();
        for item in json
            .get("list")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if hits.len() >= limit {
                break;
            }
            // The picture's address sits at the top of the entry; `image` carries only the caption.
            let Some(path) = item.get("imgLarge").and_then(|v| v.as_str()) else {
                continue;
            };
            hits.push(ImageHit::new(
                item.pointer("/image/caption")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default(),
                format!("{HOST}{path}"),
                page(item),
                "openi",
            ));
        }
        Ok(hits)
    }
}

// The article the figure sits in: PMC's own page, or the search view naming it.
fn page(item: &Value) -> String {
    item.get("pmc_url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("http"))
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{HOST}{}",
                item.get("detailedQueryURL")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
            )
        })
}

// One query, re-asked a few times: the endpoint answers an HTML error page on a share of requests, and a stop ends the waiting.
fn fetch(url: &str, ctx: &Ctx) -> Result<Value> {
    let mut left = ATTEMPTS;
    loop {
        match http::get_json(url, ctx.stop()) {
            Ok(json) => return Ok(json),
            Err(e) => {
                left -= 1;
                if left == 0 || !ctx.stop().pause(RESPITE) {
                    return Err(e);
                }
            }
        }
    }
}
