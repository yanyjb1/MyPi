// The Met's collection pictures, through its search and object APIs.

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::ImageHit;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:met";

const SEARCH: &str = "https://collectionapi.metmuseum.org/public/collection/v1.1/search";
const OBJECT: &str = "https://collectionapi.metmuseum.org/public/collection/v1/objects";
// Ids to ask for beyond the wanted count, since an object without a usable picture is dropped.
const SPARE: usize = 3;

pub(super) struct Met;

impl super::dispatch::Source for Met {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = (limit + SPARE).min(40).max(limit);
        let url = format!(
            "{SEARCH}?q={}&hasImages=true&limit={want}",
            encode_query(query)
        );
        let json = http::get_json(&url, ctx.stop())?;
        let Some(ids) = json.get("objectIDs").and_then(|v| v.as_array()) else {
            return Ok(Vec::new());
        };
        let mut hits = Vec::new();
        for id in ids {
            if hits.len() >= limit {
                break;
            }
            let Some(id) = id.as_u64() else {
                continue;
            };
            // The search answers identifiers only, so each picture costs one object read; a dead object is skipped.
            let Ok(object) = http::get_json(&format!("{OBJECT}/{id}"), ctx.stop()) else {
                continue;
            };
            let picture =
                field(&object, "primaryImageSmall").or_else(|| field(&object, "primaryImage"));
            let Some(image_url) = picture else {
                continue;
            };
            hits.push(ImageHit::new(
                caption(&object),
                image_url,
                field(&object, "objectURL").unwrap_or_default(),
                "met",
            ));
        }
        Ok(hits)
    }
}

fn field<'a>(object: &'a Value, key: &str) -> Option<&'a str> {
    object
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

// Title, maker and date as one line: the three the catalogue puts on a label.
fn caption(object: &Value) -> String {
    let mut parts = Vec::new();
    for key in ["title", "artistDisplayName", "objectDate"] {
        if let Some(value) = field(object, key) {
            parts.push(value);
        }
    }
    parts.join(", ")
}
