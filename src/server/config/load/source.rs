use std::path::Path;

use anyhow::Context as _;
use serde_yaml::{Mapping, Value as Yaml};

use super::super::builtin;
use super::super::notice::ConfigNotice;
use super::super::paths::{self, ConfigPaths};
use super::super::registry;
use super::super::write;
use super::types::Layers;

impl Layers {
    pub(super) fn read(paths: &ConfigPaths, notices: &mut Vec<ConfigNotice>) -> Self {
        let mut project = None;
        let mut global = None;
        for (origin, path) in paths.config_files() {
            let file = path.display().to_string();
            match read_layer(&path) {
                Ok(map) => {
                    unknown_top(&path, notices);
                    match origin {
                        paths::Origin::Project => project = Some((path.clone(), map)),
                        paths::Origin::Global => global = Some((path.clone(), map)),
                    }
                }
                Err(problem) => notices.push(super::super::notice::warn_args(
                    "config",
                    &file,
                    "config_unreadable",
                    "next_layer",
                    serde_json::json!({"detail": problem}),
                )),
            }
        }
        Layers { project, global }
    }
}

pub(super) fn read_layer(path: &Path) -> Result<Mapping, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let root: Yaml = serde_yaml::from_str(&text).map_err(|e| e.to_string())?;
    let top = root
        .as_mapping()
        .ok_or_else(|| "the file must be a mapping".to_string())?;
    let config = top
        .get("config")
        .ok_or_else(|| "missing the `config:` block".to_string())?;
    config
        .as_mapping()
        .cloned()
        .ok_or_else(|| "`config:` must be a mapping".to_string())
}

pub(super) fn unknown_top(path: &Path, notices: &mut Vec<ConfigNotice>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(root) = serde_yaml::from_str::<Yaml>(&text) else {
        return;
    };
    let Some(map) = root.as_mapping() else { return };
    for key in map.keys() {
        if let Some(name) = key.as_str()
            && name != "config"
        {
            notices.push(super::super::notice::warn(
                name,
                &path.display().to_string(),
                "config_unknown_top_key",
                "ignored",
            ));
        }
    }
}

/// The built-in tree, written where the root misses a file. A profile whose prompt any root already
/// carries is left whole, because a directory of that name is the user's.
pub(super) fn seed(paths: &ConfigPaths) -> anyhow::Result<()> {
    let Some(root) = paths.global_root() else {
        return Ok(());
    };
    builtin::install(root, |inside| skip(paths, inside))
}

// A file the root already holds somewhere else, or one this build carries no reader for.
fn skip(paths: &ConfigPaths, inside: &Path) -> bool {
    #[cfg(not(feature = "browser"))]
    if inside == Path::new("web-rules.json") || inside.starts_with("web-rulesets") {
        return true;
    }
    held_profile(paths, inside)
}

fn held_profile(paths: &ConfigPaths, inside: &Path) -> bool {
    let Ok(rest) = inside.strip_prefix(paths::PROFILES_SUBDIR) else {
        return false;
    };
    let Some(name) = rest
        .components()
        .next()
        .and_then(|c| c.as_os_str().to_str())
    else {
        return false;
    };
    paths
        .profiles_dirs()
        .iter()
        .any(|(_, dir)| dir.join(name).join(paths::SYSTEM_FILE).is_file())
}

/// `config.yaml` where the root carries none, rendered from the key table, with the default model
/// written into it when one is known.
pub(super) fn template(paths: &ConfigPaths, default_model: Option<&str>) -> anyhow::Result<()> {
    let Some(root) = paths.global_root() else {
        return Ok(());
    };
    if !paths.config_files().is_empty() {
        return Ok(());
    }
    let config = root.join(paths::CONFIG_FILE);
    std::fs::create_dir_all(root)?;
    std::fs::write(&config, registry::template())
        .with_context(|| format!("failed to write {}", config.display()))?;
    if let Some(id) = default_model {
        write::write_key(&config, &["config", "server", "api", "defaultModel"], id)?;
    }
    println!("mypi: wrote {}", config.display());
    Ok(())
}

pub(super) fn child<'a>(map: &'a Mapping, path: &str) -> Option<&'a Mapping> {
    let mut cur = map;
    for seg in path.split('.').filter(|s| !s.is_empty()) {
        cur = cur.get(seg)?.as_mapping()?;
    }
    Some(cur)
}
