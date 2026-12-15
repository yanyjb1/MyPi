// The web's own outline: HTML, CSS, and JS sorters with suffix dispatch.

pub(crate) mod css;
mod dispatch;
pub(crate) mod html;
pub(crate) mod js;

pub(super) use dispatch::kind;
pub(crate) use dispatch::{shape, table};
