// NASA Image and Video Library pictures, through its search API.

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::{ImageHit, MIN_SIDE, overscan};
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:nasa";

pub(super) struct Nasa;

impl super::dispatch::Source for Nasa {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let want = overscan(limit, 100);
        let url = format!(
            "https://images-api.nasa.gov/search?q={}&media_type=image&page_size={want}",
            encode_query(query)
        );
        let json = http::get_json(&url, ctx.stop())?;
        let mut hits = Vec::new();
        if let Some(items) = json.pointer("/collection/items").and_then(|v| v.as_array()) {
            for item in items {
                if hits.len() >= limit {
                    break;
                }
                let Some(pick) = pick_image(item) else {
                    continue;
                };
                let data = item.pointer("/data/0");
                let caption = data
                    .and_then(|d| d.get("title"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        data.and_then(|d| d.get("description"))
                            .and_then(|v| v.as_str())
                    })
                    .unwrap_or_default();
                let nasa_id = data
                    .and_then(|d| d.get("nasa_id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                if nasa_id.is_empty() {
                    continue;
                }
                let source_url = format!("https://images.nasa.gov/details/{nasa_id}");
                hits.push(ImageHit::new(caption, pick.href, source_url, "nasa"));
            }
        }
        Ok(hits)
    }
}

struct Pick {
    href: String,
}

// The clearest plain image link: a jpeg variant no narrower than the filter, the widest one under a sane ceiling.
fn pick_image(item: &Value) -> Option<Pick> {
    let links = item.get("links")?.as_array()?;
    let mut best: Option<(String, u64)> = None;
    for link in links {
        let href = link
            .get("href")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        // A canonical tiff is the archive master, not something to show.
        if !(href.ends_with(".jpg") || href.ends_with(".jpeg")) {
            continue;
        }
        let width = link.get("width").and_then(|v| v.as_u64()).unwrap_or(0);
        let height = link.get("height").and_then(|v| v.as_u64()).unwrap_or(0);
        if width < MIN_SIDE as u64 || height < MIN_SIDE as u64 {
            continue;
        }
        // Prefer the widest that still fits a display ceiling; keep a wider one only as a fallback.
        let fits_ceiling = width <= 2400;
        let better = match &best {
            None => true,
            Some((_, current)) => {
                let current_fits = *current <= 2400;
                (fits_ceiling && !current_fits)
                    || (fits_ceiling == current_fits && width > *current)
            }
        };
        if better {
            best = Some((href.to_string(), width));
        }
    }
    best.map(|(href, _)| Pick { href })
}
