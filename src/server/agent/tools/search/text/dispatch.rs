// Text search dispatch: the source contract, the name-to-source table and one query's run.

use anyhow::{Result, anyhow};

use super::hit::TextHit;
use super::{arxiv, baidu, bing, google, output, pubmed};
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::search::ctx::Ctx;

// The text sources read here without a browser, one list for the schema and the table.
pub(crate) const NAMES: &[&str] = &[
    google::NAME,
    bing::NAME,
    baidu::NAME,
    pubmed::NAME,
    arxiv::NAME,
];

// What one source answers: a batch of titled links for one query.
pub(super) trait Source: Sync {
    fn name(&self) -> &'static str;
    fn search(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<TextHit>>;
}

// The one source behind a name, or none for an unknown one.
fn source(name: &str) -> Option<&'static dyn Source> {
    match name {
        google::NAME => Some(&google::Google),
        bing::NAME => Some(&bing::Bing),
        baidu::NAME => Some(&baidu::Baidu),
        pubmed::NAME => Some(&pubmed::PubMed),
        arxiv::NAME => Some(&arxiv::Arxiv),
        _ => None,
    }
}

// One query against one source, rendered for the model.
pub(crate) fn run(env: &Env, query: &str, provider: &str, limit: usize) -> Result<String> {
    let source = source(provider).ok_or_else(|| anyhow!("unknown text source {provider:?}"))?;
    let ctx = Ctx { env };
    let hits: Vec<TextHit> = source.search(query, limit, &ctx)?;
    Ok(output::render(source.name(), &hits))
}
