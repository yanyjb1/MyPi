// The `edit` tool: replace one unique run of text.

use anyhow::{Context as _, Result, anyhow, bail};
use serde_json::Value;

use super::lang::{self, verdict::Outcome};
use super::license;
use super::text::{self, Eol};
use super::transaction::fault;
use crate::server::agent::tools::contract::env::{Env, Slot};
use crate::server::agent::tools::contract::halt::INTERRUPTED;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::spec::{Args, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;
use crate::server::agent::tools::workspace::write_atomic;

const PATH: usize = 0;
const OLD: usize = 1;
const NEW: usize = 2;
const UNFOLD: usize = 3;

const PARAMS: &[Param] = &[
    Param::new(
        "path",
        Kind::Text,
        "Target file path (must already be read or grepped in this conversation).",
    ),
    Param::new(
        "old",
        Kind::Text,
        "Exact text to replace; must match uniquely once in the file (include surrounding lines if it appears multiple times).",
    ),
    Param::new(
        "new",
        Kind::Text,
        "Replacement text (`\"\"` deletes `old`).",
    ),
    Param::df(
        "unfold",
        Kind::Flag,
        "Expand all batch static-check and test diagnostics instead of folding.",
        "false",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "edit",
    about: "Part of the FS family (`read`, `grep`, `edit`, `write`). Replaces one unique exact text span in a previously read or grepped file, with disk-drift protection and optional language syntax gate / batch audit so targeted edits stay safe without manual shell checks.",
    fields: "- How it differs from plain text replace: Requires prior `read` or `grep` authorization and verifies the file has not changed on disk since you last saw it, preventing blind overwrites. Preserves existing `LF`/`CRLF` line endings.\n\
             - Safety & checks: When language support is enabled, a dry-run syntax gate rejects unparseable edits before writing; batch static checks and targeted unit tests run once per message and attach to the last modifying call (skipped when language support is disabled).\n\
             - Failure recovery: Fails if the file is unauthorized or drifted on disk (re-`read` or `grep` it), or if `old` matches 0 times or multiple times (include more surrounding lines to make `old` unique, or use `write` for full rewrites).",
    params: PARAMS,
    run,
    summary: summary::path,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let path = args.str(PATH)?;
    let p = env.workspace.resolve(&path, true)?;
    let old = args.str(OLD)?;
    let new = args.str(NEW)?;
    let unfold = args.flag(UNFOLD)?;

    let license = license::require_approved(
        env,
        &p,
        "is unauthorized: read or grep it in this conversation before editing",
    )?;

    let git_facts = crate::git::facts(&p);
    let stop = env.stop.clone();
    let lang_support = env.lang_support;
    let edited = env.workspace.with_write(&p, || {
        let raw = std::fs::read_to_string(&p).context("failed to read file")?;
        if !license.matches(&raw) {
            bail!(
                "`{}` changed on disk after it was read; read or grep it again before editing",
                p.display()
            );
        }
        let ending = Eol::of(&raw);
        let plain = ending.plain(&raw);
        let table = lang::table(&p, &plain);
        let mut edited = exact_text(&plain, &table, &p, &old, &new)?;
        if lang_support && let Some(parse) = lang::parse(&p) {
            match parse(&edited.text, &p, &stop) {
                Outcome::Parsed | Outcome::Skipped(_) => {}
                Outcome::Stopped => bail!("{INTERRUPTED}"),
                Outcome::Unparsed(why) => {
                    bail!(
                        "syntax gate rejected edit (nothing written): {}",
                        fault::unparsed(&why)
                    );
                }
            }
        }
        edited.text = ending.write(&edited.text);
        write_atomic(&p, &edited.text)?;
        Ok(edited)
    });
    let edited = match edited {
        Ok(edited) => edited,
        Err(e) => {
            if e.to_string().contains("changed on disk") {
                env.seen.revoke(&p);
            }
            return Err(e);
        }
    };
    license::note_written(env, &p, &edited.text, git_facts);

    let last = edited.at.saturating_add(edited.lines.saturating_sub(1));
    let out = format!("{}: {}", edited.receipt, p.display());
    let call_id = env.current.clone();
    license::push_shell(
        env,
        &call_id,
        &p,
        unfold,
        false,
        vec![Slot {
            landing: Some((edited.at, last)),
            insert_at: out.lines().count(),
        }],
    );
    Ok(ToolOutput::with_memo(out, edited.memo))
}

// One exact replacement: the new text, the item around it, the receipt, and where it landed.
pub(crate) struct Edited {
    pub(crate) text: String,
    pub(crate) memo: Value,
    pub(crate) receipt: String,
    pub(crate) at: usize,
    pub(crate) lines: usize,
}

// A draft carries no name of its own, so its caller hands one; a path naming no language stains nothing.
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
                at,
                lines: new_lines,
            })
        }
        n => Err(anyhow!(
            "`old` appears {n} times in `{}`; include more surrounding lines to make it unique",
            path.display()
        )),
    }
}
