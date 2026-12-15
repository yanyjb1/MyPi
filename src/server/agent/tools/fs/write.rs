// The `write` tool: overwrite a whole file, delete a file, or queue a no-shell `.commitmessage`.

use std::path::Path;

use anyhow::{Context as _, Result};

use super::license;
use super::transaction::{self, Kind};
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::spec::{Args, Kind as ArgKind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const DELETE_FILE: &str = "__DELETE_FILE__";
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
    about: "Part of the FS family (`read`, `grep`, `splice`/`edit`, `write`). Creates a new file or overwrites an existing one verbatim (prefer `splice` or `edit` for targeted changes). Joins the batch's shared file transaction and, when language support is enabled, its static check and targeted test audit on the last modifying call.",
    fields: "- Requirements & behavior: Parent directory must already exist. Overwriting an existing file requires prior `read` or `grep` authorization and preserves existing `CRLF`/`LF` line endings. When language support is enabled and the language has a parser, syntax errors are reported as `[i] fmt · not parsed: ...` with line details while still writing the file.\n\
             - Cross-file macros: `@@COPY(path:a..b)@@` and `@@CUT(path:a..b)@@` pull lines from another authorized file in this batch without re-generating them; a bare `@@COPY(a..b)@@` stays literal here because a whole-file write replaces the file.\n\
             - No-shell sessions only (literal text when a shell tool is available): Designed to complete the edit-format-commit loop without shell access—writing `.commitmessage` at the workspace root formats modified files (when language support is enabled, revoking authorization for reformatted files) and creates a git commit; writing `content: \"__DELETE_FILE__\"` deletes an already-read, unmodified file.",
    params: PARAMS,
    run,
    summary: summary::path,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    transaction::run(env, Kind::Write, args)
}

pub(crate) fn is_commit_message(env: &Env, path: &Path) -> bool {
    env.bare_hands()
        && path.file_name().is_some_and(|name| name == COMMIT_MESSAGE)
        && path.parent() == Some(env.workspace.cwd().as_path())
}

pub(crate) fn commit_message(env: &mut Env, path: &Path, message: &str) -> ToolOutput {
    env.run.plan.pending = Some(message.to_string());
    ToolOutput::text(format!(
        "commit queued for {}: {} (commits once this batch's check passes)",
        path.display(),
        message.lines().next().unwrap_or("")
    ))
}

pub(crate) fn delete(env: &mut Env, path: &Path) -> Result<ToolOutput> {
    let license =
        license::require_approved(env, path, "is unauthorized: read it before deleting it")?;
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
    env.run.lang.forget(path);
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

pub(crate) fn content_words() -> (&'static str, &'static str) {
    (DELETE_FILE, COMMIT_MESSAGE)
}
