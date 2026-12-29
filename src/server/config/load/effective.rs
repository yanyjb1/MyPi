// The merge over the layers, and the two reads that answer out of it.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::json;
use serde_yaml::Mapping;

use super::super::model::{self, ModelsConfig};
use super::super::notice::warn_args;
use super::super::registry::{self, ConfigValue, TypedKey, Value};
use super::super::schema::{
    KEY_CONFIG_SERVER_API_DEFAULT_MODEL, KEY_CONFIG_SERVER_PLATFORM_HOME,
    KEY_CONFIG_SERVER_PLATFORM_TIMEZONE, KEY_CONFIG_UI_TUI_THEME_SYNTAX,
};
use super::super::themes;
use super::check::{check, walk_unknown};
use super::source::child;
use super::types::{Config, ConfigState, Effective, Layers};

impl Config {
    // One key, as the merged values hold it.
    pub fn get<T: ConfigValue>(&self, key: TypedKey<T>) -> T {
        let state = self.inner.state.read().unwrap_or_else(|e| e.into_inner());
        match state.effective.values.get(key.full()) {
            Some(value) => T::extract(value).unwrap_or_else(|| T::fallback(key.key().default)),
            None => T::fallback(key.key().default),
        }
    }

    // One key by name: a front end asks with the string it was given, and a model entry answers whole.
    pub fn get_json(&self, key: &str) -> Result<serde_json::Value, String> {
        if let Some(value) = self.resolved(key) {
            return Ok(value);
        }
        if model::is_model_key(key) {
            return self.inner.models.get(key).map(|value| value.to_json());
        }
        if registry::lookup(key).is_none() {
            return Err(format!("unknown key: {key}"));
        }
        let state = self.inner.state.read().unwrap_or_else(|e| e.into_inner());
        state
            .effective
            .values
            .get(key)
            .map(Value::to_json)
            .ok_or_else(|| format!("unknown key: {key}"))
    }

    // Every warning the load and its later merges produced, once each.
    pub fn notices(&self) -> Vec<crate::server::config::ConfigNotice> {
        let mut out = self.inner.load_notices.clone();
        out.extend(
            self.inner
                .state
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .effective
                .notices
                .iter()
                .cloned(),
        );
        if let Ok(runtime) = self.inner.runtime.lock() {
            out.extend(runtime.iter().cloned());
        }
        let mut seen = HashSet::new();
        out.retain(|notice| {
            seen.insert((
                notice.key.clone(),
                notice.file.clone(),
                notice.problem.clone(),
            ))
        });
        out
    }

    // The merge run again over the layers as they stand, after a write changed one of them.
    pub(super) fn refresh(&self) {
        let mut state = self.inner.state.write().unwrap_or_else(|e| e.into_inner());
        state.effective = merge(&state.layers, &self.inner.models);
    }

    // The keys whose answer is more than the stored value: a front end reads what they mean.
    fn resolved(&self, key: &str) -> Option<serde_json::Value> {
        if key == KEY_CONFIG_SERVER_PLATFORM_TIMEZONE.full() {
            return Some(serde_json::Value::String(crate::platform::time::display()));
        }
        if key == KEY_CONFIG_SERVER_PLATFORM_HOME.full() {
            return Some(
                crate::platform::env::tilde_home().map_or(serde_json::Value::Null, |home| {
                    serde_json::Value::String(home.to_string_lossy().into_owned())
                }),
            );
        }
        if key == KEY_CONFIG_UI_TUI_THEME_SYNTAX.full() {
            return Some(serde_json::Value::String(self.palette()));
        }
        if key == KEY_CONFIG_SERVER_API_DEFAULT_MODEL.full() {
            return Some(match self.default_model() {
                Some(model) => {
                    serde_json::Value::String(format!("{}:{}", model.provider_name, model.entry.id))
                }
                None => serde_json::Value::Null,
            });
        }
        None
    }

    // A palette is answered as the file it means: the front end reads that file itself.
    fn palette(&self) -> String {
        let named = self.get(KEY_CONFIG_UI_TUI_THEME_SYNTAX);
        let named = crate::platform::env::expand(&named)
            .unwrap_or_else(|| std::path::PathBuf::from(&named));
        let root = self
            .paths()
            .global_root()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        themes::locate(&root, &named.to_string_lossy())
            .to_string_lossy()
            .into_owned()
    }
}

// One value per table row, from the highest layer carrying a usable one.
pub(super) fn merge(layers: &Layers, models: &ModelsConfig) -> Effective {
    let mut notices = Vec::new();
    let mut ordered: Vec<(String, &Mapping)> = Vec::new();
    if let Some((path, map)) = &layers.project {
        ordered.push((path.display().to_string(), map));
    }
    if let Some((path, map)) = &layers.global {
        ordered.push((path.display().to_string(), map));
    }

    let mut values: HashMap<&'static str, Value> = HashMap::new();
    for key in registry::config_keys() {
        let mut chosen: Option<(usize, Value)> = None;
        let mut bad: Option<(String, String)> = None;
        for (index, (file, map)) in ordered.iter().enumerate() {
            let Some(raw) = child(map, key.path).and_then(|m| m.get(key.name)) else {
                continue;
            };
            match key.parse(raw) {
                Ok(value) => {
                    chosen = Some((index, value));
                    break;
                }
                Err(problem) => {
                    if bad.is_none() {
                        bad = Some((file.clone(), problem));
                    }
                }
            }
        }
        let used = match &chosen {
            Some((index, _)) => ordered[*index].0.clone(),
            None => "default".to_string(),
        };
        if let Some((file, problem)) = bad {
            notices.push(warn_args(
                key.full,
                &file,
                "config_value_bad",
                &used,
                json!({"detail": problem}),
            ));
        }
        let value = chosen
            .map(|(_, value)| value)
            .unwrap_or_else(|| key.default_value());
        values.insert(key.full, value);
    }

    let mut warned: HashSet<String> = HashSet::new();
    for (file, map) in &ordered {
        walk_unknown(map, "config", file, &mut notices, &mut warned);
    }

    let mut effective = Effective { values, notices };
    check(&mut effective, models);
    effective
}

// The state a fresh read of the layers produces.
pub(super) fn compose(layers: Layers, models: &ModelsConfig) -> ConfigState {
    let effective = merge(&layers, models);
    ConfigState { layers, effective }
}
