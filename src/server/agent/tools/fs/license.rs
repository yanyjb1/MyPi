// Shared file-write licensing, session write ledger, and audit shell registration.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashSet};
use std::hash::Hasher;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use super::lang;
use super::transaction::fault::{Shell, Slot};
use crate::server::agent::tools::contract::env::Env;

// The session's reading memory: one module card per directory, and the stamp of every file it has read. A compaction clears it, because the conversation no longer holds what was shown.
#[derive(Debug, Default)]
pub struct Seen {
    // Module directories whose context card has been shown.
    pub dirs: HashSet<PathBuf>,
    // Every file the model has read in this conversation: its license to write it.
    pub files: BTreeMap<PathBuf, License>,
}

impl Seen {
    // Drop all remembered directories and file licenses (called after compaction).
    pub(crate) fn clear(&mut self) {
        self.dirs.clear();
        self.files.clear();
    }

    // Record one file's text as the version this conversation has seen.
    pub(crate) fn stamp(&mut self, path: PathBuf, text: &str) {
        self.files.insert(path, License::of(text));
    }

    // Record a pre-hashed licence (e.g. from streaming a plain-text file).
    pub(crate) fn stamp_license(&mut self, path: PathBuf, license: License) {
        self.files.insert(path, license);
    }

    // Take away one file's licence to be written until it is read again.
    pub(crate) fn revoke(&mut self, path: &Path) {
        if let Some(license) = self.files.get_mut(path) {
            license.approval = false;
        }
    }
}

// One file's licence to be written by `splice`: a read granted it, a batch that is not whole or a drift on disk can revoke it.
#[derive(Debug, Clone)]
pub struct License {
    // A read or a clean write granted it; a batch that is not whole revokes it.
    pub approval: bool,
    // The content hash at the granting moment; a write is refused if the file no longer matches.
    pub hash: String,
}

impl License {
    // A licence over one text's UTF-8 bytes, granted now.
    pub fn of(text: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        hasher.write(text.as_bytes());
        Self::from_hash(hasher.finish())
    }

    // A licence from a streaming byte hash over the full file.
    pub fn from_hash(hash: u64) -> Self {
        Self {
            approval: true,
            hash: format!("{hash:016x}"),
        }
    }

    // Does this text still stand where the licence was granted?
    pub fn matches(&self, text: &str) -> bool {
        self.hash == License::of(text).hash
    }
}

// Every file this session touched, and what git knew of it before the model did: the record a commit reads to name its paths and to keep the user's own work out of them.
#[derive(Debug, Default)]
pub struct Ledger {
    // One row per file the session wrote, created or deleted, in the order it first touched them.
    pub files: Vec<Written>,
}

// One file's turn in the session: what it was before the model reached it, and whether it has changed since.
#[derive(Debug, Clone)]
pub struct Written {
    // The file's real path.
    pub path: PathBuf,
    // Whether git tracked it when the session first touched it.
    pub tracked: bool,
    // Whether git already held an uncommitted change of the user's when the session first touched it: a commit then must not name the file, or their work rides under the model's message.
    pub dirty: bool,
    // Whether the model deleted it.
    pub deleted: bool,
}

impl Ledger {
    // The row for one file, made on first sight with whether git tracked it and whether it already carried the user's own change.
    pub fn open(&mut self, path: PathBuf, git: (bool, bool)) -> &mut Written {
        let at = match self.files.iter().position(|held| held.path == path) {
            Some(at) => at,
            None => {
                let (tracked, dirty) = git;
                self.files.push(Written {
                    path,
                    tracked,
                    dirty,
                    deleted: false,
                });
                self.files.len() - 1
            }
        };
        &mut self.files[at]
    }

    // Record one file one tool just wrote.
    pub fn note(&mut self, path: PathBuf, git: (bool, bool)) {
        let row = self.open(path, git);
        row.deleted = false;
    }

    pub fn gone(&mut self, path: PathBuf, tracked: bool) {
        let row = self.open(path, (tracked, false));
        row.deleted = true;
    }
}

// Require an approved read license for `path`, revoking any unapproved entry on failure.
pub(crate) fn require_approved(env: &mut Env, path: &Path, message: &str) -> Result<License> {
    if let Some(license) = env.seen.files.get(path).filter(|held| held.approval) {
        return Ok(license.clone());
    }
    env.seen.revoke(path);
    bail!("`{}` {message}", path.display());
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
    if !env.defaults.lang_support || slots.is_empty() {
        return;
    }
    let Some((root, shown)) = audit_home(path) else {
        return;
    };
    env.run.plan.shells.push(Shell {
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
