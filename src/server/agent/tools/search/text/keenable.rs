// Keenable's public keyless search endpoint: POST JSON, returns structured hits.

use std::sync::Arc;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::http;
use super::hit::TextHit;
use crate::platform::stop::Stop;

pub(super) const NAME: &str = "HTTP:keenable";

const ENDPOINT: &str = "https://api.keenable.ai/v1/search/public";
const HEADERS: [(&str, &str); 2] = [("Accept", "application/json"), ("X-Keenable-Title", "mypi")];

pub(super) struct Keenable;

impl super::dispatch::Source for Keenable {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let body = json!({
            "query": query,
            "max_results": limit,
        })
        .to_string();
        let raw = http::post_json(ENDPOINT, &body, &HEADERS, stop)?;
        let value: Value =
            serde_json::from_str(&raw).map_err(|e| anyhow!("bad JSON from keenable: {e}"))?;
        let Some(results) = value.get("results").and_then(Value::as_array) else {
            return Ok(Vec::new());
        };
        let mut hits = Vec::new();
        for item in results {
            if hits.len() >= limit {
                break;
            }
            let Some(url) = item.get("url").and_then(Value::as_str) else {
                continue;
            };
            if !url.starts_with("http") {
                continue;
            }
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(url);
            let snippet = item
                .get("snippet")
                .and_then(Value::as_str)
                .unwrap_or_default();
            hits.push(TextHit::new(title, url, snippet));
        }
        Ok(hits)
    }
}
