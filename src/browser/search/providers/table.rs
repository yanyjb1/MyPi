// The static registry: every engine's name, and the boxed provider each one stands for.

use super::super::provider::SearchProvider;
use super::{baidu, bing, google};

// The engine names, read by the schema and the error text: one entry here and one in PROVIDERS.
pub(crate) const NAMES: &[&str] = &[google::NAME, bing::NAME, baidu::NAME];

pub(crate) const PROVIDERS: &[&dyn SearchProvider] = &[&google::Google, &bing::Bing, &baidu::Baidu];
