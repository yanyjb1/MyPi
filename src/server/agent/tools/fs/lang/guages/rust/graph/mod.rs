// Rust's module graph: unit resolution, syntax scanning, and neighbourhood view.

mod hub;
mod syntax;
mod view;

pub(crate) use hub::HUB;
pub(super) use syntax::{strip_attrs, strip_vis};
