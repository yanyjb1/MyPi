// The config handle, the state behind it, and the layers one merge reads.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use serde_yaml::Mapping;

use super::super::model::ModelsConfig;
use super::super::notice::ConfigNotice;
use super::super::paths::ConfigPaths;
use super::super::registry::Value;
#[cfg(feature = "browser")]
use super::super::rules::Rules;

#[derive(Clone)]
pub struct Config {
    pub(super) inner: Arc<Inner>,
}

pub(super) struct Inner {
    pub(super) paths: ConfigPaths,
    pub(super) models: ModelsConfig,
    // The source layers and the merge over them: one write refreshes both under one lock.
    pub(super) state: RwLock<ConfigState>,
    // The site rules the browser domain narrows a page with: read once, beside `config.yaml`.
    #[cfg(feature = "browser")]
    pub(super) web_rules: Arc<Rules>,
    pub(super) load_notices: Vec<ConfigNotice>,
    pub(super) runtime: std::sync::Mutex<Vec<ConfigNotice>>,
}

pub(super) struct ConfigState {
    pub(super) layers: Layers,
    pub(super) effective: Effective,
}

// The layers one process merges: the startup project's file above the global one.
pub(super) struct Layers {
    pub(super) project: Option<(PathBuf, Mapping)>,
    pub(super) global: Option<(PathBuf, Mapping)>,
}

#[derive(Default)]
pub struct Effective {
    pub values: HashMap<&'static str, Value>,
    pub notices: Vec<ConfigNotice>,
}