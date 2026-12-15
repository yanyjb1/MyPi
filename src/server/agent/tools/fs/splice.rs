// The `splice` tool: replace whole lines by number, many ranges in one file.

use anyhow::Result;

use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::fs::transaction::{self, Kind};
use crate::server::agent::tools::spec::{Args, Kind as ArgKind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const EDIT_FIELDS: &[Param] = &[
    Param::req(
        "start",
        ArgKind::Axis,
        "First line to replace: `N <opening word>` (e.g. `12 pub`, bare `12` for blank line; 1-3 opening words max).",
    ),
    Param::req(
        "end",
        ArgKind::Axis,
        "Last line to replace (inclusive): `N <opening word>` (e.g. `25 }`, bare `25` for blank line; 1-3 opening words max).",
    ),
    Param::req(
        "new",
        ArgKind::Text,
        "Replacement text (`\"\"` deletes the range). Supports `@@COPY(a..b)@@`, `@@CUT(a..b)@@`, and cross-file `@@COPY(path:a..b)@@` / `@@CUT(path:a..b)@@`.",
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
        "Non-overlapping `{start, end, new}` ranges (`start <= end`). Multiple calls on one file in the same message merge atomically.",
    ),
    Param::df(
        "unfold",
        ArgKind::Flag,
        "Expand all diagnostics and test output for this batch instead of folding.",
        "false",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "splice",
    about: "Anchor-checked batch 1-based inclusive line editor requiring prior `read` or `grep` authorization. Verifies opening-word anchors, merges edits atomically, and defers formatting so line numbers stay stable.",
    fields: "Get coordinates from `read` (`:!skeleton`/`:!item`) or `grep`. When language support is enabled, a syntax gate rejects unparseable edits and batch checks/tests run on the last write. Any non-`OK` outcome revokes file authorization (re-`read` or `grep` before retrying). `@@COPY`/`@@CUT` copy or move 1-based line ranges without re-emitting code.",
    params: PARAMS,
    run,
    summary: summary::path,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    transaction::run(env, Kind::Splice, args)
}
