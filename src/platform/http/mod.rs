// Hand-written HTTP/1.1 client and high-level capped GET helper with multi-hop redirects.

mod client;
mod get;
pub mod server;

pub use client::{Body, Connector, Method, Request, Response, fetch};
pub(crate) use get::{GetOptions, get, send};
