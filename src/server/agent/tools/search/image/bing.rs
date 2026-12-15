// Bing Images: the tool names no browser, so the cards come from the browser domain, which drives the search tab.

use anyhow::Result;

use super::dispatch::Ctx;
use super::hit::ImageHit;

pub(super) const NAME: &str = "IMAGE:bing";

pub(super) struct Bing;

impl super::dispatch::Source for Bing {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let cards = crate::browser::find_image(
            &ctx.env.defaults.browser,
            ctx.env.session,
            query,
            limit,
            ctx.stop(),
        )?;
        Ok(cards
            .into_iter()
            .map(|card| ImageHit::new(card.caption, card.image_url, card.source_url, "bing"))
            .collect())
    }
}
