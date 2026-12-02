// Where the persistent browser profile lives.

use std::path::PathBuf;

use crate::server::config::BrowserOptions;

pub(crate) fn profile_dir(cfg: &BrowserOptions) -> PathBuf {
    cfg.profile_dir.clone().unwrap_or_else(|| {
        crate::platform::env::data_dir()
            .join("browser")
            .join("profile")
    })
}
