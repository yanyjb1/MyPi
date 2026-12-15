// The `final` tool: a child's draft, its exact-match edits, and the one submit.

use anyhow::{Result, bail};

use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::contract::view::CallRecord;
use crate::server::agent::tools::spec::{Args, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

use super::answer;

const TYPE: usize = 0;
const CONTENT: usize = 1;
const OLD: usize = 2;
const NEW: usize = 3;

pub(crate) const PARAMS: &[Param] = &[
    Param::new(
        "type",
        Kind::Choice(&["write", "edit", "read", "submit"]),
        "Which operation this is.",
    ),
    Param::new("content", Kind::Text, "The full draft."),
    Param::new(
        "old",
        Kind::Text,
        "The text to replace. MUST match exactly and be unique.",
    ),
    Param::new(
        "new",
        Kind::Text,
        "The replacement block; an empty value removes the target.",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "final",
    about: "Edit the draft a subagent leaves behind. `submit` writes the answer file and ends the \
            task; it must be the only call in its message.",
    fields: "type is always needed. type=write: content. type=edit: old and new. \
            type=read and type=submit: nothing else; submit needs a non-empty draft.",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let child = env
        .defaults
        .source
        .child(env.session)
        .ok_or_else(|| anyhow::anyhow!("`final` is only available to a subagent"))?;
    let draft = child.draft();
    match args.choice(TYPE)?.as_str() {
        "write" => {
            reject_extra(args, "write", &[OLD, NEW])?;
            draft.write(&args.str(CONTENT)?)?;
            Ok(ToolOutput::text("draft written"))
        }
        "edit" => {
            reject_extra(args, "edit", &[CONTENT])?;
            let text = draft.read()?;
            let (updated, receipt) = replace_exact(&text, &args.str(OLD)?, &args.str(NEW)?)?;
            draft.write(&updated)?;
            Ok(ToolOutput::text(receipt))
        }
        "read" => {
            reject_extra(args, "read", &[CONTENT, OLD, NEW])?;
            let text = draft.read()?;
            if text.is_empty() {
                Ok(ToolOutput::text("(empty draft)"))
            } else {
                Ok(ToolOutput::text(text))
            }
        }
        "submit" => {
            reject_extra(args, "submit", &[CONTENT, OLD, NEW])?;
            anyhow::ensure!(
                env.run.batch.len() == 1,
                "`submit` must be the only call in its message"
            );
            let text = draft.read()?;
            anyhow::ensure!(!text.trim().is_empty(), "the draft is empty");
            answer::write(child.answer(), &text)?;
            child.submit();
            Ok(ToolOutput::text(format!("submitted {}", child.answer().display())).stop())
        }
        _ => unreachable!(),
    }
}

// Replace one unique exact text span inside the in-memory draft.
fn replace_exact(text: &str, old: &str, new: &str) -> Result<(String, String)> {
    let old = old.replace("\r\n", "\n");
    let new = new.replace("\r\n", "\n");
    anyhow::ensure!(!old.is_empty(), "`old` must not be empty");
    match text.matches(&old).count() {
        0 => bail!("`old` not found in draft (check whitespace/indentation or re-read the draft)"),
        1 => {
            let pos = text.find(&old).expect("count == 1 checked above");
            let from = text[..pos].matches('\n').count() + 1;
            let old_lines = old.lines().count().max(1);
            let new_lines = new.lines().count();
            let updated = text.replacen(&old, &new, 1);
            let total = updated.lines().count();
            let to = from + old_lines - 1;
            let below = new_lines as i64 - old_lines as i64;
            let receipt = format!(
                "replaced lines {from}-{to} ({old_lines}) with {new_lines} lines; below {below:+}; \
                 draft now {total} lines"
            );
            Ok((updated, receipt))
        }
        n => bail!(
            "`old` appears {n} times in draft; include more surrounding lines to make it unique"
        ),
    }
}

// Reject fields that do not apply to the chosen operation.
fn reject_extra(args: &Args, op: &str, forbidden: &[usize]) -> Result<()> {
    for &idx in forbidden {
        anyhow::ensure!(
            args.opt_str(idx)?.is_none(),
            "`{}` is not used with type={op}",
            PARAMS[idx].name
        );
    }
    Ok(())
}

// One line for a history listing: the operation.
fn summary(call: &CallRecord) -> String {
    let op = summary::field(call, "type").unwrap_or_default();
    summary::flat(&op)
}
