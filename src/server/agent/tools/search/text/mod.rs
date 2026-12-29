// Text search: one query against one source (or `HTTP:public` across all general web sources), answered as titled links.

mod arxiv;
mod baidu;
mod bing;
mod dispatch;
mod duckduckgo;
mod exa;
mod google;
mod hackernews;
mod hit;
mod keenable;
mod output;
mod public;
mod pubmed;
mod web;

pub(super) use dispatch::{NAMES, run};
