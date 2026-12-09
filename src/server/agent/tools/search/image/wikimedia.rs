// Wikimedia Commons pictures, through the MediaWiki search API.

use anyhow::Result;

use super::Ctx;
use super::hit::{ImageHit, MIN_SIDE};
use super::http;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:wikimedia";

// The width a served thumbnail is drawn at, so the model reads a bounded file instead of a multi-megabyte original.
const THUMB_WIDTH: u32 = 1600;

pub(super) struct Wikimedia;

impl super::Source for Wikimedia {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        // Ask for more than needed, since the size filter drops some of them.
        let want = (limit * 2).clamp(limit, 50);
        let url = format!(
            "https://commons.wikimedia.org/w/api.php?action=query&generator=search\
             &gsrsearch={}&gsrnamespace=6&gsrlimit={want}&prop=imageinfo\
             &iiprop=url|size|extmetadata&iiurlwidth={THUMB_WIDTH}&format=json",
            encode_query(query)
        );
        let json = http::get_json(&url, ctx.stop())?;
        let mut hits = Vec::new();
        if let Some(pages) = json.pointer("/query/pages").and_then(|p| p.as_object()) {
            for page in pages.values() {
                if hits.len() >= limit {
                    break;
                }
                let Some(info) = page.pointer("/imageinfo/0") else {
                    continue;
                };
                if !large_enough(info) {
                    continue;
                }
                let Some(image_url) = info
                    .get("thumburl")
                    .or_else(|| info.get("url"))
                    .and_then(|v| v.as_str())
                else {
                    continue;
                };
                let source_url = info
                    .get("descriptionurl")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let caption = caption_of(page, info);
                hits.push(ImageHit::new(caption, image_url, source_url, "wikimedia"));
            }
        }
        Ok(hits)
    }
}

fn large_enough(info: &serde_json::Value) -> bool {
    let side = |key: &str| info.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
    side("width") >= MIN_SIDE as u64 && side("height") >= MIN_SIDE as u64
}

// The description as plain words, falling back to the object name and then the file title.
fn caption_of(page: &serde_json::Value, info: &serde_json::Value) -> String {
    let field = |path: &str| -> String {
        info.pointer(path)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let description = field("/extmetadata/ImageDescription/value");
    if !description.trim().is_empty() {
        return description;
    }
    let object = field("/extmetadata/ObjectName/value");
    if !object.trim().is_empty() {
        return object;
    }
    page.get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim_start_matches("File:")
        .to_string()
}
