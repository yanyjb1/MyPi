// Text search: one query against one source, answered as titled links.

mod arxiv;
mod baidu;
mod bing;
mod dispatch;
mod google;
mod hit;
mod output;
mod pubmed;
mod web;

pub(super) use dispatch::{NAMES, run};
