// One image result: the words it carries, where the file is, and the page that shows it.

use super::super::clean;

// The shortest side a picture must reach to be worth showing the model.
pub(super) const MIN_SIDE: u32 = 250;

// Ask for extra hits since some are dropped by size, but never past the cap nor below the count asked.
pub(super) fn overscan(limit: usize, cap: usize) -> usize {
    (limit.saturating_mul(2)).min(cap).max(limit)
}

// A caption longer than this is cut: an image source's description can carry a page of prose, and the model needs a line.
const CAPTION_MAX: usize = 200;

#[derive(Debug, Clone)]
pub(super) struct ImageHit {
    pub caption: String,
    pub image_url: String,
    pub source_url: String,
    pub provider: String,
}

impl ImageHit {
    pub(super) fn new(
        caption: impl Into<String>,
        image_url: impl Into<String>,
        source_url: impl Into<String>,
        provider: impl Into<String>,
    ) -> Self {
        Self {
            caption: clean::plain(&caption.into(), CAPTION_MAX),
            image_url: image_url.into(),
            source_url: source_url.into(),
            provider: provider.into(),
        }
    }
}
