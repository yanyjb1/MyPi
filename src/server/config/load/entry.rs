// The handle's construction: seed, read the model file, render the template, read the layers.

use std::sync::{Arc, Mutex, RwLock};

use anyhow::{Context as _, anyhow};

use super::super::model;
use super::super::paths;
use super::super::paths::ConfigPaths;
#[cfg(feature = "browser")]
use super::super::rules;
use super::effective;
use super::source;
use super::types::{Config, Inner, Layers};

impl Config {
    pub fn load() -> anyhow::Result<Self> {
        Self::read(ConfigPaths::startup())
    }

    fn read(paths: ConfigPaths) -> anyhow::Result<Self> {
        // The tree lands first: `models.yml` is one of the files a machine without one starts from.
        source::seed(&paths)?;
        let models_path = paths.models_file().ok_or_else(|| {
            anyhow!(
                "no {} under the global root {} — the directory is not writable",
                paths::MODELS_FILE,
                paths
                    .global_root()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "(none)".into())
            )
        })?;
        let text = std::fs::read_to_string(&models_path)
            .with_context(|| format!("failed to read {}", models_path.display()))?;
        let models = model::parse(&text, &models_path.display().to_string())?;
        let mut notices = models.1;
        let first = models
            .0
            .alphabetical_default()
            .map(|m| format!("{}:{}", m.provider_name, m.entry.id));
        source::template(&paths, first.as_deref())?;
        let layers = Layers::read(&paths, &mut notices);
        let state = effective::compose(layers, &models.0);
        #[cfg(feature = "browser")]
        let web_rules = Arc::new(rules::load(&paths, &mut notices));
        Ok(Config {
            inner: Arc::new(Inner {
                paths,
                models: models.0,
                state: RwLock::new(state),
                #[cfg(feature = "browser")]
                web_rules,
                load_notices: notices,
                runtime: Mutex::new(Vec::new()),
            }),
        })
    }
}