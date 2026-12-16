// GBIF occurrence photos: specimen and field images published by biodiversity collections, sharpest when the query is a species name.

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::{ImageHit, overscan};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:gbif";

const SEARCH: &str = "https://api.gbif.org/v1/occurrence/search";
const PAGE: &str = "https://www.gbif.org/occurrence";

pub(super) struct Gbif;

impl super::dispatch::Source for Gbif {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = overscan(limit, 50);
        let url = format!(
            "{SEARCH}?q={}&mediaType=StillImage&limit={want}\
             &fields=key,scientificName,media,references",
            encode_query(query)
        );
        let json = http::get_json(&url, ctx.stop())?;
        let mut hits = Vec::new();
        for record in json
            .get("results")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if hits.len() >= limit {
                break;
            }
            let Some(image_url) = picture(record) else {
                continue;
            };
            hits.push(ImageHit::new(
                record
                    .get("scientificName")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default(),
                image_url,
                page(record),
                "gbif",
            ));
        }
        Ok(hits)
    }
}

// The first media entry that is a still picture; a record also lists sound and video, and the format is often absent.
fn picture(record: &Value) -> Option<&str> {
    let media = record.get("media")?.as_array()?;
    media.iter().find_map(|entry| {
        let kind = entry
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if kind != "StillImage" {
            return None;
        }
        entry
            .get("identifier")
            .and_then(|v| v.as_str())
            .filter(|u| u.starts_with("http"))
    })
}

// The page the publisher gave for the record, falling back to GBIF's own occurrence page.
fn page(record: &Value) -> String {
    record
        .get("references")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("http"))
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{PAGE}/{}",
                record.get("key").and_then(|v| v.as_u64()).unwrap_or(0)
            )
        })
}
