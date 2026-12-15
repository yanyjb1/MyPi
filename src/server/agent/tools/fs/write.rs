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
    Param::req(
        "path",
        ArgKind::Text,
        "Target file path (parent directory must exist).",
    ),
    Param::req(
        "content",
        ArgKind::Text,
        "Full file content verbatim. Supports cross-file `@@COPY(path:a..b)@@` and `@@CUT(path:a..b)@@`.",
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
    about: "Create a new file or overwrite an existing one verbatim (prefer `splice`/`edit` for targeted edits). Joins the batch transaction and static-check/test audit.",
    fields: "Overwriting requires prior `read` or `grep` authorization and preserves `LF`/`CRLF`. No-shell sessions only: writing `.commitmessage` at workspace root formats and commits; `content: \"__DELETE_FILE__\"` deletes an authorized unmodified file.",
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
