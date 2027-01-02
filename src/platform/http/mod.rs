// Hand-written HTTP/1.1 client and high-level capped GET helper with multi-hop redirects.

mod client;
mod get;
pub mod server;

pub use client::{Body, Connector, Method, Request, RequestBody, Response, fetch, measure_body};
pub(crate) use get::{GetOptions, get, send};
