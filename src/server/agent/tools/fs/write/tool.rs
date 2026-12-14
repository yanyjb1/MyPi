// The `write` tool: overwrite a whole file. The batch's audit checks it after the batch's last write; this call judges the text, writes it as it came, and hands the file's shell to the audit.

use std::path::Path;

use anyhow::{Context as _, Result};

use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::fs::transaction::{self, Kind};
use crate::server::agent::tools::spec::{Args, Kind as ArgKind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

// What `content` says instead of a file's text: the file is deleted.
const DELETE_FILE: &str = "__DELETE_FILE__";

// The name a commit message is written to, at the workspace root.
const COMMIT_MESSAGE: &str = ".commitmessage";

const PARAMS: &[Param] = &[
    Param::new(
        "path",
        ArgKind::Text,
        "Target file path (parent directory must exist).",
    ),
    Param::new(
        "content",
        ArgKind::Text,
        "Full file content to write verbatim. Supports `@@COPY(path:a..b)@@` and `@@CUT(path:a..b)@@`, where `path` is read from the working directory: a copy stands for those lines, a cut stands for them and deletes them from the file they came from.",
    ),
    Param::df(
        "unfold",
        ArgKind::Flag,
        "Expand all diagnostics and test output for this batch instead of folding.",
        "false",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "write",
    about: "Part of the FS family (`read`, `grep`, `splice`/`edit`, `write`). Creates a new file or **overwrites** an existing one verbatim (prefer `edit`/`splice` for targeted changes). Joins the batch's shared static check and targeted test audit reported at the end of the last file-modifying call in the message.",
    fields: "Parent directory must already exist. Preserves existing `CRLF`/`LF` line endings when overwriting. If the file's language has a parser, syntax errors are reported as `[unparsed]` with line details while still writing the file; wait for the batch's check output for the full compiler/linter verdict.\n\
             - Macros: `@@COPY(path:a..b)@@` and `@@CUT(path:a..b)@@` reach another file this batch may read; a bare `@@COPY(a..b)@@` is literal text here, since a whole-file write has no file of its own to name.\n\
             - No-shell sessions only (treated as literal text when a shell tool is available): writing `.commitmessage` at the workspace root formats all modified files with their language formatters (revoking read authorization for reformatted files) and creates a git commit; writing `content: \"__DELETE_FILE__\"` deletes an already-read, unmodified file.",
    params: PARAMS,
    run,
    summary: summary::path,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    transaction::run(env, Kind::Write, args)
}

// The commit message is the workspace root's own name and nothing else, and only where no shell could have committed on its own.
pub(crate) fn is_commit_message(env: &Env, path: &Path) -> bool {
    env.bare_hands()
        && path.file_name().is_some_and(|name| name == COMMIT_MESSAGE)
        && path.parent() == Some(env.workspace.cwd().as_path())
}

// Hand the message to the audit, which commits once its check has passed. Two writes in one batch keep the last word, and nothing lands on disk.
pub(crate) fn commit_message(env: &mut Env, path: &Path, message: &str) -> ToolOutput {
    env.pending = Some(message.to_string());
    ToolOutput::text(format!(
        "commit queued for {}: {} (commits once this batch's check passes)",
        path.display(),
        message.lines().next().unwrap_or("")
    ))
}

// Delete one file the model asked to remove. The file must have been read, and must still hold what was read: a file the user changed since is theirs again, and the model reads it first.
pub(crate) fn delete(env: &mut Env, path: &Path) -> Result<ToolOutput> {
    let Some(license) = env
        .seen
        .files
        .get(path)
        .cloned()
        .filter(|held| held.approval)
    else {
        env.seen.revoke(path);
        anyhow::bail!(
            "`{}` is unauthorized: read it before deleting it",
            path.display()
        );
    };
    let text = std::fs::read_to_string(path).context("failed to read file")?;
    anyhow::ensure!(
        license.matches(&text),
        "`{}` changed on disk since it was read: read it again before deleting it",
        path.display()
    );
    let root = crate::git::root(&env.workspace.cwd());
    let tracked = root.as_ref().is_some_and(|root| {
        crate::git::relative(root, path).is_some_and(|name| crate::git::tracked(root, &name))
    });
    env.workspace.with_write(path, || {
        std::fs::remove_file(path).context("failed to delete it")
    })?;
    env.lang.forget(path);
    env.seen.files.remove(path);
    env.ledger.gone(path.to_path_buf(), tracked);
    Ok(ToolOutput::text(format!(
        "deleted {}{}",
        path.display(),
        if tracked {
            " (tracked: it joins this batch's commit)"
        } else {
            " (untracked: git holds no version of it)"
        }
    )))
}

// The two content words that mean something other than a file's own text.
pub(crate) fn content_words() -> (&'static str, &'static str) {
    (DELETE_FILE, COMMIT_MESSAGE)
}
