// The `splice` tool: replace whole lines by number, many ranges in one file.

use anyhow::Result;

use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::fs::transaction::{self, Kind};
use crate::server::agent::tools::spec::{Args, Kind as ArgKind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const EDIT_FIELDS: &[Param] = &[
    Param::new(
        "start",
        ArgKind::Axis,
        "First line to replace: `N <opening word>` (e.g. `12 pub`, or bare `12` for a blank line). Keep it as short as possible—1 opening word is ideal, up to 3 words max.",
    ),
    Param::new(
        "end",
        ArgKind::Axis,
        "Last line to replace (inclusive): `N <opening word>` (e.g. `25 }`, or bare `25` for a blank line). Keep it as short as possible—1 opening word is ideal, up to 3 words max.",
    ),
    Param::new(
        "new",
        ArgKind::Text,
        "Replacement text (`\"\"` deletes the range). Supports `@@COPY(a..b)@@` and `@@CUT(a..b)@@`, and their cross-file forms `@@COPY(path:a..b)@@` and `@@CUT(path:a..b)@@`, where `path` is read from the working directory.",
    ),
];

const PARAMS: &[Param] = &[
    Param::new(
        "path",
        ArgKind::Text,
        "Target file path (must already be read or grepped in this conversation).",
    ),
    Param::new(
        "edits",
        ArgKind::Objects(EDIT_FIELDS),
        "Non-overlapping `{start, end, new}` ranges to replace in order. Multiple `splice` calls on one file in the same message merge into one atomic write.",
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
    about: "Part of the FS family (`read`, `grep`, `splice`, `write`). Batch 1-based inclusive line editor requiring prior `read` or `grep` authorization. Static checks (`Rust`, `Python`, `Go`, `HTML/CSS/JS`, `C/C++`, `Notebook`) and targeted unit tests (`Rust`, `Python`, `Go`, `R`) run once per message and appear at the end of the last `splice`/`write` call.",
    fields: "- Choosing coordinates: Use `read`'s structural opening and closing line numbers to replace a whole function, method, or block. For a single line, comment, or pinpoint edit inside a larger block, run `grep` (which returns exact hit lines with enclosing structure and authorizes the file) or `read` a path suffixed `:!item` rather than counting unnumbered lines by hand.\n\
             - Anchors: `start` and `end` use the 1-based line number plus its shortest opening prefix—1 word is ideal (e.g. `12 pub`, `25 }`), up to 3 opening words max (bare `N` for blank lines). `start <= end`, within file bounds, applied in order (`OVERLAP` rejects only the overlapping edit while the rest still apply).\n\
             - Syntax gate & authorization: Supported parsers validate edited blocks and reject unparseable ones. Any `splice` outcome other than `OK` revokes authorization for that file—re-`read` or `grep` it before editing again.\n\
             - Macros: `@@COPY(a..b)@@` inserts 1-based lines `a..b` from the file's pre-message state; `@@CUT(a..b)@@` moves them and deletes the original lines. `@@COPY(path:a..b)@@` and `@@CUT(path:a..b)@@` reach any file this batch may read; a cross-file cut lands as a deletion in that file, and its answer reports it when the batch has no call of its own for that file.",
    params: PARAMS,
    run,
    summary: summary::path,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    transaction::run(env, Kind::Splice, args)
}
