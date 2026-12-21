// Local OpenAI-compatible mock HTTP gateway for TUI and orchestra benchmarks.

mod http;
mod sse;

pub(crate) use http::Gateway;
