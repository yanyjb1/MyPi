// Openverse pictures, through its open image API.

use anyhow::{Result, anyhow};

use super::super::http;
use super::dispatch::Ctx;
use super::hit::{ImageHit, MIN_SIDE, overscan};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:openverse";

pub(super) struct Openverse;

impl super::dispatch::Source for Openverse {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = overscan(limit, 50);
        let url = format!(
            "https://api.openverse.org/v1/images/?q={}&page_size={want}&mature=false",
            encode_query(query)
        );
        // Anonymous quota is easily exhausted; a 429 becomes a hint toward the sources that have none.
        let json = http::get_json(&url, ctx.stop()).map_err(|e| {
            if e.to_string().contains("429") {
                anyhow!(
                    "openverse is rate limited right now (anonymous quota); try IMAGE:wikimedia or IMAGE:bing instead"
                )
            } else {
                e
            }
        })?;
        let mut hits = Vec::new();
        if let Some(results) = json.get("results").and_then(|r| r.as_array()) {
            for item in results {
                if hits.len() >= limit {
                    break;
                }
                if !large_enough(item) {
                    continue;
                }
                let Some(image_url) = item.get("url").and_then(|v| v.as_str()) else {
                    continue;
                };
                let source_url = item
                    .get("foreign_landing_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let caption = item
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let provider = item
                    .get("provider")
                    .and_then(|v| v.as_str())
                    .unwrap_or("openverse");
                hits.push(ImageHit::new(caption, image_url, source_url, provider));
            }
        }
        Ok(hits)
    }
}

fn large_enough(item: &serde_json::Value) -> bool {
    let side = |key: &str| item.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
    side("width") >= MIN_SIDE as u64 && side("height") >= MIN_SIDE as u64
}
