// Zenodo records: figures and supplementary pictures deposited beside papers.

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::{ImageHit, overscan};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:zenodo";

const SEARCH: &str = "https://zenodo.org/api/records";
// Formats the model can read straight; a tiff master beside them is not one.
const VIEWABLE: &[&str] = &[".png", ".jpg", ".jpeg", ".gif", ".webp"];

pub(super) struct Zenodo;

impl super::dispatch::Source for Zenodo {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = overscan(limit, 50);
        let url = format!(
            "{SEARCH}?q={}&type=image&size={want}&sort=bestmatch",
            encode_query(query)
        );
        let json = http::get_json(&url, ctx.stop())?;
        let mut hits = Vec::new();
        for record in json
            .pointer("/hits/hits")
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
                    .pointer("/metadata/title")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default(),
                image_url,
                record
                    .pointer("/links/self_html")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default(),
                "zenodo",
            ));
        }
        Ok(hits)
    }
}

// The first deposited file the model can read as a picture.
fn picture(record: &Value) -> Option<&str> {
    let files = record.get("files")?.as_array()?;
    files.iter().find_map(|file| {
        let key = file
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !VIEWABLE.iter().any(|ext| key.ends_with(ext)) {
            return None;
        }
        file.pointer("/links/self").and_then(|v| v.as_str())
    })
}
