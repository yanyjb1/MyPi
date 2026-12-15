// The `edit` tool: batch exact-match text replacement routed through the shared file transaction.

use anyhow::Result;

use super::transaction::{self, Kind};
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::spec::{Args, Kind as ArgKind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const EDIT_FIELDS: &[Param] = &[
    Param::req(
        "old",
        ArgKind::Text,
        "Exact text to replace; must match uniquely once in the pre-message snapshot.",
    ),
    Param::req(
        "new",
        ArgKind::Text,
        "Replacement text (`\"\"` deletes `old`). Supports `@@COPY(a..b)@@`, `@@CUT(a..b)@@`, and cross-file `@@COPY(path:a..b)@@` / `@@CUT(path:a..b)@@`.",
    ),
];

const PARAMS: &[Param] = &[
    Param::req(
        "path",
        ArgKind::Text,
        "Target file path (must already be read or grepped).",
    ),
    Param::req(
        "edits",
        ArgKind::Objects(EDIT_FIELDS),
        "Non-overlapping `{old, new}` replacements applied against the pre-message snapshot. Multiple calls on one file in the same message merge atomically.",
    ),
    Param::df(
        "unfold",
        ArgKind::Flag,
        "Expand all batch static-check and test diagnostics instead of folding.",
        "false",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "edit",
    about: "Batch exact-match text editor requiring prior `read` or `grep` authorization. Merges edits on a file within one message into an atomic write with drift protection, syntax gate, and batch audit.",
    fields: "Preserves `LF`/`CRLF`. When language support is enabled, a syntax gate rejects unparseable edits and batch checks/tests run on the last write. Any non-`OK` outcome revokes file authorization (re-`read` or `grep` before retrying). `@@COPY`/`@@CUT` copy or move 1-based line ranges without re-emitting code.",
    params: PARAMS,
    run,
    summary: summary::path,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    transaction::run(env, Kind::Edit, args)
}
