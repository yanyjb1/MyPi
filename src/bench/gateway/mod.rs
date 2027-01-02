// Local OpenAI-compatible mock HTTP gateway for TUI and orchestra benchmarks.

mod corpus;
mod http;
mod sse;

pub(crate) use http::{BenchFixtures, Gateway};
