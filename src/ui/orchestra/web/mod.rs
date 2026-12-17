// Local observer web view: HTTP + SSE server for watching an experiment and typing human turns.

mod hub;

pub(crate) use hub::WebHub;
