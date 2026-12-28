// HTML parsing, CSS selector matching, noise filtering, and Markdown rendering shared by `browser`, `fetch`, and `search`.

mod dom;
mod filter;
mod markdown;
mod selector;

pub(crate) use dom::{Dom, parse};
#[cfg(feature = "browser")]
pub(crate) use filter::{CHROME, DROP};
pub(crate) use filter::Region;
#[cfg(feature = "browser")]
pub(crate) use markdown::html_to_markdown;
pub(crate) use markdown::render;
