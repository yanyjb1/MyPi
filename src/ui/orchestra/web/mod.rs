// Local observer web view: tails JSONL output files over SSE and bridges human turns.

mod hub;
mod routes;
mod stream;

pub(crate) use hub::WebViewer;
