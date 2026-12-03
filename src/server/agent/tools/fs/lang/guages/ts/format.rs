// The TypeScript formatter: biome sets a text as the project itself configures it, and that answer is what a commit writes back.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use super::parse::{biome, config, ignored};
use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::gate;
use crate::server::agent::tools::fs::lang::graph::Loader;

// The text as biome sets it in its own project. `None` = no biome, a stopped turn, a path the configuration excludes, or a text it would not lay out; a commit then leaves the file as it is.
pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let mut cmd = Command::new(biome());
    cmd.arg("format")
        .arg("--javascript-formatter-enabled=true")
        .arg(format!("--stdin-file-path={}", path.display()));
    if let Some(config) = config(path, &Loader::new()) {
        cmd.current_dir(&config);
        cmd.arg(format!("--config-path={}", config.display()));
    }
    let ran = gate::run(cmd, Some(text.as_bytes()), stop).ok()?;
    if ran.code != Some(0) || ignored(&ran.err) {
        return None;
    }
    Some(ran.out)
}
