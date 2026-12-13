// splice: replace whole lines by number, many ranges at once.

pub(crate) mod edit;
pub(crate) mod fmt;
pub(crate) mod receipt;
mod tool;

pub(crate) use edit::{mass_text, parse_range};
pub(crate) use tool::TOOL;
