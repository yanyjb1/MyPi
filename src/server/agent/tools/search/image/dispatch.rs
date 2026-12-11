// Image search dispatch: the source contract, the run context, the name-to-source table and one query's run.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::hit::ImageHit;
use super::{
    europe_pmc, gbif, inaturalist, met, nasa, openi, openverse, output, pubchem, sciencebase,
    wikimedia, zenodo,
};
#[cfg(feature = "browser")]
use super::bing;
use crate::server::agent::tools::contract::env::Env;

// The open HTTP sources, read here without a browser.
pub(crate) const NAMES: &[&str] = &[
    wikimedia::NAME,
    openverse::NAME,
    europe_pmc::NAME,
    nasa::NAME,
    met::NAME,
    sciencebase::NAME,
    openi::NAME,
    zenodo::NAME,
    inaturalist::NAME,
    gbif::NAME,
    pubchem::NAME,
];

// Bing's image source, which drives a browser tab; only when the browser is built in.
#[cfg(feature = "browser")]
pub(crate) const BING: &str = bing::NAME;

// What one source answers: a batch of captioned pictures for one query.
pub(super) trait Source: Sync {
    fn name(&self) -> &'static str;
    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>>;
}

// The conditions a source runs under: the session's environment, whose stop flag cuts a blocked read.
pub(super) struct Ctx<'a> {
    pub env: &'a Env,
}

impl Ctx<'_> {
    pub(super) fn stop(&self) -> &Arc<crate::platform::stop::Stop> {
        &self.env.stop
    }
}

// The one source behind a name, or none for an unknown one.
fn source(name: &str) -> Option<&'static dyn Source> {
    match name {
        #[cfg(feature = "browser")]
        bing::NAME => Some(&bing::Bing),
        wikimedia::NAME => Some(&wikimedia::Wikimedia),
        openverse::NAME => Some(&openverse::Openverse),
        europe_pmc::NAME => Some(&europe_pmc::EuropePmc),
        nasa::NAME => Some(&nasa::Nasa),
        met::NAME => Some(&met::Met),
        sciencebase::NAME => Some(&sciencebase::ScienceBase),
        openi::NAME => Some(&openi::OpenI),
        zenodo::NAME => Some(&zenodo::Zenodo),
        inaturalist::NAME => Some(&inaturalist::INaturalist),
        gbif::NAME => Some(&gbif::Gbif),
        pubchem::NAME => Some(&pubchem::PubChem),
        _ => None,
    }
}

// One query against one source, rendered for the model.
pub(crate) fn run(env: &Env, query: &str, provider: &str, limit: usize) -> Result<String> {
    let source = source(provider).ok_or_else(|| anyhow!("unknown image source {provider:?}"))?;
    let ctx = Ctx { env };
    let hits: Vec<ImageHit> = source.images(query, limit, &ctx)?;
    Ok(output::render(source.name(), &hits))
}
