// Hacker News via Algolia's public keyless search API.

use std::sync::Arc;

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::hit::TextHit;
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "HTTP:hackernews";

const SEARCH: &str = "https://hn.algolia.com/api/v1/search";
const ITEM: &str = "https://news.ycombinator.com/item?id=";

pub(super) struct HackerNews;

impl super::dispatch::Source for HackerNews {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let url = format!("{SEARCH}?query={}&hitsPerPage={limit}", encode_query(query));
        let json = http::get_json(&url, stop)?;
        let Some(items) = json.get("hits").and_then(Value::as_array) else {
            return Ok(Vec::new());
        };
        let mut hits = Vec::new();
        for item in items {
            if hits.len() >= limit {
                break;
            }
            let id = item
                .get("objectID")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let title = item
                .get("title")
                .or_else(|| item.get("story_title"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or_default();
            if title.is_empty() && id.is_empty() {
                continue;
            }
            let url = item
                .get("url")
                .or_else(|| item.get("story_url"))
                .and_then(Value::as_str)
                .filter(|s| s.starts_with("http"))
                .map(str::to_string)
                .unwrap_or_else(|| format!("{ITEM}{id}"));
            let snippet = summary(item, id);
            let heading = if title.is_empty() {
                url.as_str()
            } else {
                title
            };
            hits.push(TextHit::new(heading, url.as_str(), &snippet));
        }
        Ok(hits)
    }
}

fn summary(item: &Value, id: &str) -> String {
    let mut parts = Vec::new();
    if let Some(points) = item.get("points").and_then(Value::as_u64) {
        parts.push(format!("{points} pts"));
    }
    if let Some(comments) = item.get("num_comments").and_then(Value::as_u64) {
        parts.push(format!("{comments} comments"));
    }
    if let Some(author) = item.get("author").and_then(Value::as_str)
        && !author.is_empty()
    {
        parts.push(format!("by {author}"));
    }
    if !id.is_empty() {
        parts.push(format!("{ITEM}{id}"));
    }
    parts.join(" · ")
}
