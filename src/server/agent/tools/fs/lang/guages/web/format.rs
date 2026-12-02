// The web formatter: biome sets a page, a stylesheet or a script as the repository itself configures it, and that answer is what a commit writes back.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;

use super::parse::round;

pub(crate) fn layout(text: &str, path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let ran = round(text, path, None, stop)?;
    if ran.stopped || ran.code != Some(0) || ran.err.contains("is ignored") {
        return None;
    }
    Some(ran.out)
}
