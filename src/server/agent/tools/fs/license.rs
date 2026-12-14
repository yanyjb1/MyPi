// Shared file-write licensing, post-write bookkeeping, and audit shell registration.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use super::lang;
use crate::server::agent::tools::contract::env::{Env, License, Shell, Slot};

// Require an approved read license for `path`, revoking any unapproved entry on failure.
pub(crate) fn require_approved(env: &mut Env, path: &Path, message: &str) -> Result<License> {
    if let Some(license) = env.seen.files.get(path).filter(|held| held.approval) {
        return Ok(license.clone());
    }
    env.seen.revoke(path);
    bail!("`{}` {message}", path.display());
}

// Bookkeeping after a clean write: invalidate language cache, stamp read license, and record git facts.
pub(crate) fn note_written(env: &mut Env, path: &Path, shown: &str, git_facts: (bool, bool)) {
    env.lang.forget(path);
    env.seen.stamp(path.to_path_buf(), shown);
    env.ledger.note(path.to_path_buf(), git_facts);
}

// Register one call's audit shell for batch-end static checking and targeted tests.
pub(crate) fn push_shell(
    env: &mut Env,
    call_id: &str,
    path: &Path,
    unfold: bool,
    seam: bool,
    slots: Vec<Slot>,
) {
    if !env.lang_support || slots.is_empty() {
        return;
    }
    let Some((root, shown)) = audit_home(path) else {
        return;
    };
    env.shells.push(Shell {
        call_id: call_id.to_string(),
        mine: shown,
        root,
        file: path.to_path_buf(),
        unfold,
        seam,
        slots,
    });
}

// The check/test unit a written file belongs to, and how that unit names the file.
fn audit_home(path: &Path) -> Option<(PathBuf, String)> {
    if let Some(checker) = lang::checker(path) {
        let root = (checker.unit)(path)?;
        let shown = (checker.shown)(&root, path);
        return Some((root, shown));
    }
    let support = lang::tests(path)?;
    let root = (support.unit)(path)?;
    let shown = lang::graph::view::rel(&root, path);
    Some((root, shown))
}
