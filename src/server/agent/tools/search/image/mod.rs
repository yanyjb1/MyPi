// Image search: one query against one source, returning captioned pictures already filtered to a usable size.

#[cfg(feature = "browser")]
mod bing;
mod dispatch;
mod europe_pmc;
mod gbif;
mod hit;
mod http;
mod inaturalist;
mod met;
mod nasa;
mod openi;
mod openverse;
mod output;
mod pubchem;
mod sciencebase;
mod wikimedia;
mod zenodo;

#[cfg(feature = "browser")]
pub(super) use dispatch::BING;
pub(super) use dispatch::{NAMES, run};
