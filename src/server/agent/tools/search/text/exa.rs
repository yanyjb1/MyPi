// Exa's public MCP search endpoint: JSON-RPC over HTTP, keyless by default and upgraded when EXA_API_KEY is set.

use std::sync::Arc;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::http;
use super::hit::TextHit;
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "HTTP:exa";

const ENDPOINT: &str = "https://mcp.exa.ai/mcp";
const HEADERS: [(&str, &str); 2] = [
    ("Accept", "application/json, text/event-stream"),
    ("x-exa-source", "mypi"),
];

pub(super) struct Exa;

impl super::dispatch::Source for Exa {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let mut url = format!("{ENDPOINT}?tools=web_search_exa");
        if let Ok(key) = std::env::var("EXA_API_KEY") {
            let key = key.trim();
            if !key.is_empty() {
                url.push_str("&exaApiKey=");
                url.push_str(&encode_query(key));
            }
        }
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "web_search_exa",
                "arguments": {
                    "query": query,
                    "numResults": limit,
                }
            }
        })
        .to_string();
        let raw = http::post_json(&url, &body, &HEADERS, stop)?;
        let value = parse_rpc_body(&raw)?;
        Ok(parse_hits(&value, limit))
    }
}

// Exa MCP answers either a bare JSON-RPC object or an SSE stream carrying `data: <json>`.
fn parse_rpc_body(raw: &str) -> Result<Value> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return serde_json::from_str(trimmed).map_err(|e| anyhow!("bad JSON from exa: {e}"));
    }
    let mut last: Option<Value> = None;
    for line in trimmed.lines() {
        let Some(payload) = line.strip_prefix("data:") else {
            continue;
        };
        let payload = payload.trim();
        if payload.is_empty() || payload == "[DONE]" {
            continue;
        }
        if let Ok(parsed) = serde_json::from_str::<Value>(payload) {
            last = Some(parsed);
        }
    }
    last.ok_or_else(|| anyhow!("no JSON-RPC payload in exa response"))
}

fn parse_hits(rpc: &Value, limit: usize) -> Vec<TextHit> {
    if let Some(results) = rpc
        .pointer("/result/structuredContent/results")
        .and_then(Value::as_array)
    {
        return parse_json_results(results, limit);
    }
    let text = rpc
        .pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if text.is_empty() {
        return Vec::new();
    }
    if let Ok(parsed) = serde_json::from_str::<Value>(text)
        && let Some(results) = parsed.get("results").and_then(Value::as_array)
    {
        return parse_json_results(results, limit);
    }
    parse_text_blocks(text, limit)
}

fn parse_json_results(results: &[Value], limit: usize) -> Vec<TextHit> {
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
            .get("text")
            .or_else(|| item.get("snippet"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        hits.push(TextHit::new(title, url, snippet));
    }
    hits
}

// Exa's default text output formats each entry with `Title:`, `URL:`, and `Text:` lines.
fn parse_text_blocks(text: &str, limit: usize) -> Vec<TextHit> {
    let mut hits = Vec::new();
    let mut title = String::new();
    let mut url = String::new();
    let mut snippet = String::new();
    let mut in_text = false;

    let flush =
        |hits: &mut Vec<TextHit>, title: &mut String, url: &mut String, snippet: &mut String| {
            if !url.is_empty() && hits.len() < limit {
                let heading = if title.is_empty() {
                    url.as_str()
                } else {
                    title.as_str()
                };
                hits.push(TextHit::new(heading, url.as_str(), snippet.as_str()));
            }
            title.clear();
            url.clear();
            snippet.clear();
        };

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Title:") {
            flush(&mut hits, &mut title, &mut url, &mut snippet);
            title = rest.trim().to_string();
            in_text = false;
        } else if let Some(rest) = line.strip_prefix("URL:") {
            url = rest.trim().to_string();
            in_text = false;
        } else if let Some(rest) = line.strip_prefix("Text:") {
            snippet = rest.trim().to_string();
            in_text = true;
        } else if line.starts_with("Published Date:") || line.starts_with("Author:") {
            in_text = false;
        } else if in_text && !line.trim().is_empty() && snippet.len() < 420 {
            if !snippet.is_empty() {
                snippet.push(' ');
            }
            snippet.push_str(line.trim());
        }
    }
    flush(&mut hits, &mut title, &mut url, &mut snippet);
    hits
}
