// One provider per call: pages 1..=N through the search tab, stopping at the first page that adds nothing new.

mod bing_image;
mod hit;
mod output;
mod pace;
mod page;
mod provider;
mod providers;
mod run;

// The engines, one list for the schema, the error text and the table.
pub(crate) use bing_image::find_image;
pub(crate) use providers::NAMES as ENGINES;
pub(crate) use run::run;
