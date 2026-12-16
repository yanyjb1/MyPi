// USGS ScienceBase records: the pictures attached to earth-science items.

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::{ImageHit, overscan};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:sciencebase";

const SEARCH: &str = "https://www.sciencebase.gov/catalog/items";
const ITEM: &str = "https://www.sciencebase.gov/catalog/item";

pub(super) struct ScienceBase;

impl super::dispatch::Source for ScienceBase {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = overscan(limit, 50);
        let url = format!(
            "{SEARCH}?q={}&format=json&max={want}&fields=title,id,files",
            encode_query(query)
        );
        let json = http::get_json(&url, ctx.stop())?;
        let mut hits = Vec::new();
        for item in json
            .get("items")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if hits.len() >= limit {
                break;
            }
            let Some(image_url) = picture(item) else {
                continue;
            };
            hits.push(ImageHit::new(
                item.get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default(),
                image_url,
                format!(
                    "{ITEM}/{}",
                    item.get("id").and_then(|v| v.as_str()).unwrap_or_default()
                ),
                "sciencebase",
            ));
        }
        Ok(hits)
    }
}

// The first attachment a viewer can show; a record also carries tables, documents, and geotiffs no image viewer reads.
fn picture(item: &Value) -> Option<&str> {
    let files = item.get("files")?.as_array()?;
    files.iter().find_map(|file| {
        let kind = file
            .get("contentType")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if !matches!(
            kind,
            "image/jpeg" | "image/png" | "image/gif" | "image/webp"
        ) {
            return None;
        }
        file.get("url").and_then(|v| v.as_str())
    })
}
