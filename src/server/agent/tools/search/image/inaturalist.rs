// iNaturalist observation photos: wildlife as people found and photographed it in the field.

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::{ImageHit, MIN_SIDE, overscan};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:inaturalist";

const SEARCH: &str = "https://api.inaturalist.org/v1/observations";
// The rendition the API lists is a 200px square; the same photo sits beside it at this segment.
const LISTED: &str = "/square.";
const WANTED: &str = "/large.";

pub(super) struct INaturalist;

impl super::dispatch::Source for INaturalist {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = overscan(limit, 50);
        let url = format!(
            "{SEARCH}?q={}&photos=true&per_page={want}&order_by=votes&locale=en",
            encode_query(query)
        );
        let json = http::get_json(&url, ctx.stop())?;
        let mut hits = Vec::new();
        for observation in json
            .get("results")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if hits.len() >= limit {
                break;
            }
            let Some(image_url) = photo(observation) else {
                continue;
            };
            hits.push(ImageHit::new(
                caption(observation),
                image_url,
                observation
                    .get("uri")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default(),
                "inaturalist",
            ));
        }
        Ok(hits)
    }
}

// The first photo of the observation whose original is big enough, at its large rendition.
fn photo(observation: &Value) -> Option<String> {
    let photos = observation.get("photos")?.as_array()?;
    photos.iter().find_map(|photo| {
        let dims = photo.get("original_dimensions")?;
        let side = |key: &str| dims.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
        if side("width") < MIN_SIDE as u64 || side("height") < MIN_SIDE as u64 {
            return None;
        }
        let url = photo.get("url").and_then(|v| v.as_str())?;
        Some(url.replace(LISTED, WANTED))
    })
}

// The species as people name it locally, with the scientific name beside it when the record has one.
fn caption(observation: &Value) -> String {
    let taxon = observation.get("taxon");
    let field = |key: &str| taxon.and_then(|t| t.get(key)).and_then(|v| v.as_str());
    match (field("preferred_common_name"), field("name")) {
        (Some(common), Some(scientific)) => format!("{common} ({scientific})"),
        (Some(common), None) => common.to_string(),
        (None, Some(scientific)) => scientific.to_string(),
        (None, None) => observation
            .get("species_guess")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
    }
}
