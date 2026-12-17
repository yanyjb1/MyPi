// Image search: one query against one source, returning captioned pictures already filtered to a usable size.

mod dispatch;
mod europe_pmc;
mod gbif;
mod hit;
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

pub(super) use dispatch::{NAMES, run};
