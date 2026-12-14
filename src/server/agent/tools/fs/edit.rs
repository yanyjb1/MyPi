// The `edit` tool: batch exact-match text replacement routed through the shared file transaction.

use anyhow::{Result, anyhow};
use serde_json::Value;

use super::lang;
use super::text::{self, Eol};
use super::transaction::{self, Kind};
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::spec::{Args, Kind as ArgKind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const EDIT_FIELDS: &[Param] = &[
    Param::new(
        "old",
        ArgKind::Text,
        "Exact text to replace; must match uniquely once in the file's pre-message snapshot (include surrounding lines if it appears multiple times).",
    ),
    Param::new(
        "new",
        ArgKind::Text,
        "Replacement text (`\"\"` deletes `old`). Supports `@@COPY(a..b)@@`, `@@CUT(a..b)@@`, and cross-file `@@COPY(path:a..b)@@` / `@@CUT(path:a..b)@@`.",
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
        "Non-overlapping `{old, new}` exact replacements applied against the file's pre-message snapshot. Multiple `edit` calls on one file in the same message merge into one atomic write.",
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
    about: "Part of the FS family (`read`, `grep`, `edit`, `write`). Batch exact-match text editor requiring prior `read` or `grep` authorization. Unlike single-shot text replace, it merges all `{old, new}` edits on a file in one message into a single atomic write against a shared pre-message snapshot, with disk-drift protection and optional syntax gate / batch audit.",
    fields: "- How it differs from plain text replace: Requires prior `read` or `grep` authorization and verifies the file has not drifted on disk. Multiple edits in one call or across calls in the same message merge atomically, so paired syntax changes land together cleanly. Preserves existing `LF`/`CRLF` line endings.\n\
             - Safety, syntax gate & checks: When language support is enabled, a dry-run syntax gate validates merged edits before writing (isolating and rejecting only unparseable ones while keeping line numbers stable), and batch static checks / targeted unit tests run once per message on the last modifying call (skipped when language support is disabled). Any outcome other than `OK` revokes authorization for that file—re-`read` or `grep` it before editing again.\n\
             - Copy/Cut macros: `@@COPY(a..b)@@` inserts 1-based lines `a..b` from the file's pre-message state; `@@CUT(a..b)@@` moves them and deletes the original lines without re-emitting code. `@@COPY(path:a..b)@@` and `@@CUT(path:a..b)@@` reach any authorized file in this batch; a cross-file cut lands as a deletion in that file.\n\
             - Failure recovery: Each `{old, new}` item is matched independently against the snapshot (`OVERLAP` rejects only the overlapping edit). If an `old` snippet matches 0 times or multiple times, check indentation/context or include more surrounding lines to make it unique.",
    params: PARAMS,
    run,
    summary: summary::path,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    transaction::run(env, Kind::Edit, args)
}

// One exact replacement (used by subagent `final`).
pub(crate) struct Edited {
    pub(crate) text: String,
    pub(crate) memo: Value,
    pub(crate) receipt: String,
}

// Replace one unique exact text span in memory (used by subagent `final`).
pub(crate) fn exact_text(
    text: &str,
    table: &lang::Table,
    path: &std::path::Path,
    old: &str,
    new: &str,
) -> Result<Edited> {
    let old = Eol::Crlf.plain(old);
    let new = Eol::Crlf.plain(new);
    anyhow::ensure!(!old.is_empty(), "`old` must not be empty");

    match text.matches(old.as_ref()).count() {
        0 => Err(anyhow!(
            "`old` not found in `{}` (check whitespace/indentation or re-read the file)",
            path.display()
        )),
        1 => {
            let pos = text.find(old.as_ref()).expect("count == 1 checked above");
            let at = text::line_of(text, pos);
            let old_lines = text::lines_of(&old).len();
            let new_lines = text::lines_of(&new).len();
            let updated = text.replacen(old.as_ref(), &new, 1);
            let total = updated.lines().count();
            Ok(Edited {
                text: updated,
                memo: text::context(table, text, at, old_lines, path),
                receipt: text::receipt(at, old_lines, new_lines, total),
            })
        }
        n => Err(anyhow!(
            "`old` appears {n} times in `{}`; include more surrounding lines to make it unique",
            path.display()
        )),
    }
}
