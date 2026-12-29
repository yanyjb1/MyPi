// Text search dispatch: the source contract, the exposed name table and one query's run.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::hit::TextHit;
use super::{arxiv, hackernews, output, public, pubmed};
use crate::platform::stop::Stop;
use crate::server::agent::tools::contract::env::Env;

// Only aggregated general-web search and specialized domain sources are exposed to the model.
pub(crate) const NAMES: &[&str] = &[public::NAME, hackernews::NAME, pubmed::NAME, arxiv::NAME];

// What one source answers: a batch of titled links for one query.
pub(super) trait Source: Sync {
    fn name(&self) -> &'static str;
    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>>;
}

// The one source behind a name, or none for an unknown one.
fn source(name: &str) -> Option<&'static dyn Source> {
    match name {
        hackernews::NAME => Some(&hackernews::HackerNews),
        pubmed::NAME => Some(&pubmed::PubMed),
        arxiv::NAME => Some(&arxiv::Arxiv),
        _ => None,
    }
}

// One query against one source (or `HTTP:public` across all general web sources), rendered for the model.
pub(crate) fn run(env: &Env, query: &str, provider: &str, limit: usize) -> Result<String> {
    if provider == public::NAME {
        return public::run(query, limit, &env.stop);
    }
    let source = source(provider).ok_or_else(|| anyhow!("unknown text source {provider:?}"))?;
    let hits: Vec<TextHit> = source.search(query, limit, &env.stop)?;
    Ok(output::render(source.name(), &hits))
}
