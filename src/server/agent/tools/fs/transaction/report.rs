// What the batch's transaction leaves behind, as each call reads it: one answer per call, the audit's slots, and the licence each landed file leaves.

use anyhow::Result;

use super::super::change;
use super::super::fault;
use super::super::lang;
use super::super::lang::verdict::Outcome;
use super::super::splice::receipt::{self, Fate, Sheet};
use super::super::write;
use super::{Asked, Change, Foreign, Kind, drain};
use crate::server::agent::tools::contract::env::{Answer, Env, Shell, Slot};
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::spec::Args;

impl Answer {
    // What the front door hands the model.
    pub(crate) fn output(&self) -> ToolOutput {
        let mut out = match &self.memo {
            Some(memo) => ToolOutput::with_memo(self.text.clone(), memo.clone()),
            None => ToolOutput::text(self.text.clone()),
        };
        out.items = self.items.clone();
        if let Some(reason) = &self.refusal {
            out = out.failure(reason.clone());
        }
        out
    }
}

// The one entry point both writing tools share: this batch's file transaction, landed, answered, and handed to its siblings.
pub(crate) fn run(env: &mut Env, kind: Kind, args: &Args) -> Result<ToolOutput> {
    // A merged run already answered for this call, or the one before it did.
    if let Some(answer) = env.handed.get(&env.current).cloned() {
        return Ok(answer.output());
    }
    let raw = args.str(0)?;
    // A queued commit and a deletion never touch a file's text, so they stay the write tool's own words.
    if kind == Kind::Write && env.bare_hands() {
        let p = env.workspace.resolve(&raw, false)?;
        if write::is_commit_message(env, &p) {
            let message = args.str(1)?;
            return Ok(write::commit_message(env, &p, message.trim()));
        }
        let (delete_word, _) = write::content_words();
        if args.str(1)?.trim() == delete_word {
            return write::delete(env, &p);
        }
    }
    // A whole file may only land where its parent already stands.
    if kind == Kind::Write
        && let Some(parent) = env.workspace.resolve(&raw, false)?.parent()
    {
        anyhow::ensure!(
            parent.is_dir(),
            "parent directory does not exist: {} (create the directory first)",
            parent.display()
        );
    }

    let Some(asked) = env.plan.about(&env.current).cloned() else {
        return Ok(ToolOutput::text(format!(
            "{} {raw}: FAILED, NOTHING WRITTEN\n\n!ERROR: this call is no longer part of its batch",
            word(kind)
        ))
        .failure(format!("this call is no longer part of its batch: {raw}")));
    };
    let Some(file) = asked.file else {
        let said = asked.why.clone().unwrap_or_default();
        return Ok(ToolOutput::text(format!(
            "{} {raw}: FAILED, NOTHING WRITTEN\n\n!ERROR: {said}",
            word(kind)
        ))
        .failure(said));
    };

    // The batch's whole file transaction lands in order: a file first, the files it cuts lines out of second.
    match drain(env) {
        Some(Ok(())) => {}
        Some(Err(e)) => return Err(e),
        None => {
            return Ok(ToolOutput::text(format!(
                "{raw}: nothing was written, the turn was stopped"
            ))
            .failure(crate::server::agent::tools::contract::halt::INTERRUPTED));
        }
    }

    // Every other call of this batch whose file has landed is answered now and kept for its own turn.
    let current = env.current.clone();
    let waiting: Vec<String> = env
        .batch
        .iter()
        .map(|call| call.call_id.clone())
        .filter(|call| *call != current)
        .collect();
    for call_id in waiting {
        if env.handed.contains_key(&call_id) {
            continue;
        }
        let Some(answered) = env.plan.about(&call_id).cloned() else {
            continue;
        };
        let Some(at) = answered.file else {
            continue;
        };
        if env.plan.files[at].landed.is_none() {
            continue;
        }
        let (answer, slots) = build(env, &call_id, &answered, at);
        push_shell(env, &call_id, &answered, at, slots);
        env.handed.insert(call_id, answer);
    }

    let (answer, slots) = build(env, &current, &asked, file);
    push_shell(env, &current, &asked, file, slots);
    Ok(answer.output())
}

// The word a verdict opens with.
pub(crate) fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Write => "write",
        Kind::Splice => "splice",
    }
}

// One call's answer: its text, the memo a front end draws from, and where the audit's lines hang.
fn build(env: &Env, call_id: &str, asked: &Asked, file: usize) -> (Answer, Vec<Slot>) {
    let held = &env.plan.files[file];
    let landed = held
        .landed
        .as_ref()
        .expect("a call is answered once its file has landed");
    let raw = rel(env, &held.path);
    let mut text;
    let mut memo;
    let mut slots: Vec<Slot> = Vec::new();
    let mut failure: Option<String> = None;

    match asked.kind {
        Kind::Splice => {
            let lines: Vec<&str> = landed.shown.lines().collect();
            let base = change::lines_of(&landed.base);
            let table = lang::table(&held.path, &landed.shown);
            let base_table = lang::table(&held.path, &landed.base);
            let mut rows = Vec::new();
            for slice in &asked.items {
                if let Some(why) = &slice.why {
                    rows.push(receipt::Row::broken(slice.index, why.clone()));
                    slots.push(Slot {
                        landing: None,
                        insert_at: 0,
                    });
                    failure = Some(
                        "some ranges were refused; the file is only partly written".to_string(),
                    );
                    continue;
                }
                for at in slice.from..slice.to {
                    let Change::Line { edit, .. } = &held.changes[at] else {
                        continue;
                    };
                    let fate = Fate {
                        at: landed.spots[at].unwrap_or((0, 0)),
                        why: landed.why[at].clone(),
                    };
                    rows.push(receipt::row(
                        edit,
                        &fate,
                        &lines,
                        &base,
                        &table,
                        &base_table,
                    ));
                    slots.push(Slot {
                        landing: if landed.why[at].is_none() {
                            landed.spots[at]
                        } else {
                            None
                        },
                        insert_at: 0,
                    });
                }
            }
            let (body, drawn, marks) = receipt::build(
                &Sheet {
                    path: &raw,
                    lines: landed.shown.lines().count(),
                    real: &held.path,
                    base: &landed.base,
                },
                &rows,
            );
            text = body;
            memo = Some(drawn);
            if marks.is_empty() {
                let at = text.lines().count();
                for slot in &mut slots {
                    slot.insert_at = at;
                }
            } else {
                for (slot, mark) in slots.iter_mut().zip(marks) {
                    slot.insert_at = mark;
                }
            }
            // This call's own failed ranges, plus any cut it took from another file that did not land.
            if asked
                .items
                .iter()
                .any(|slice| (slice.from..slice.to).any(|at| landed.why[at].is_some()))
                || env
                    .plan
                    .foreign
                    .get(call_id)
                    .is_some_and(|cuts| cuts.iter().any(|cut| cut.why.is_some()))
            {
                failure =
                    Some("some ranges were refused; the file is only partly written".to_string());
            }
        }
        Kind::Write => {
            // The text this call itself sent, not an earlier call's: the file's last write may belong to a later one.
            let at = asked.items.first().map_or(0, |slice| slice.from);
            let Change::Write { text: written } = &held.changes[at] else {
                unreachable!("a write call's own change is a write")
            };
            text = format!(
                "{} {} ({bytes} bytes)",
                if held.exists { "overwrote" } else { "created" },
                held.path.display(),
                bytes = landed.shown.len()
            );
            // The parser reads the text as it landed and says its word; a write withholds nothing.
            if let Some(parse) = lang::parse(&held.path) {
                match parse(written, &held.path, &env.stop) {
                    Outcome::Parsed => {}
                    Outcome::Unparsed(why) => {
                        let said = fault::unparsed(&why);
                        text.push('\n');
                        text.push_str(&said);
                        failure = Some(said);
                    }
                    Outcome::Skipped(why) => {
                        text.push('\n');
                        text.push_str("!WARN ");
                        text.push_str(&why);
                    }
                    Outcome::Stopped => {}
                }
            }
            memo = lang::code_memo(&held.path, written)
                .and_then(|painted| serde_json::from_str(&painted).ok());
            // This call's own write may have lost to a later one, or to the whole file being refused: then nothing of it landed.
            if let Some(why) = landed.why[at].as_ref() {
                let reason = super::reason(why);
                text = format!(
                    "{} {raw}: FAILED, NOTHING WRITTEN\n\n!ERROR: {reason}",
                    word(asked.kind),
                );
                memo = None;
                failure = Some(reason);
            } else {
                slots.push(Slot {
                    landing: None,
                    insert_at: text.lines().count(),
                });
            }
        }
    }

    // The cuts this call took from other files are said here, in the answer of the call that asked for them.
    for cut in env.plan.foreign.get(call_id).into_iter().flatten() {
        text.push('\n');
        text.push_str(&foreign_block(env, cut));
    }

    // A file refused whole has one answer, and it replaces whatever the landing would have said.
    if let Some(why) = &asked.why {
        text = format!(
            "{} {raw}: FAILED, NOTHING WRITTEN\n\n!ERROR: {why}",
            word(asked.kind)
        );
        memo = None;
        slots.clear();
        failure = Some(why.clone());
    }
    (
        Answer {
            text,
            memo,
            items: vec![match failure {
                Some(reason) => crate::server::agent::request::contract::ItemOk::failed(reason),
                None => crate::server::agent::request::contract::ItemOk::ok(),
            }],
            refusal: asked.why.clone(),
        },
        slots,
    )
}

// One cut this call took from another file, as this answer shows it.
fn foreign_block(env: &Env, cut: &Foreign) -> String {
    let where_from = rel(env, &cut.path);
    let mut out = format!("{where_from}:{}", span(cut.first, cut.last));
    match &cut.why {
        None => {
            for line in &cut.taken {
                out.push_str(&format!("\n- {line}"));
            }
        }
        Some(why) => out.push_str(&format!(
            "\n  the cut from {where_from} did not land: {why}; its lines stayed where they were, so the macro only copied them"
        )),
    }
    out
}

// `first-last`, or the one line when both are the same.
fn span(first: usize, last: usize) -> String {
    if last > first {
        format!("{first}-{last}")
    } else {
        first.to_string()
    }
}

// A path as an answer names it: relative to where the session stands.
fn rel(env: &Env, path: &std::path::Path) -> String {
    let cwd = env.workspace.cwd();
    match path.strip_prefix(&cwd) {
        Ok(rest) => rest.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

// One call's audit shell: its slots, and whether a whole file replaced the text.
fn push_shell(env: &mut Env, call_id: &str, asked: &Asked, file: usize, slots: Vec<Slot>) {
    let held = &env.plan.files[file];
    if slots.is_empty() {
        return;
    }
    let Some((root, shown)) = home(held) else {
        return;
    };
    env.shells.push(Shell {
        call_id: call_id.to_string(),
        mine: shown,
        root,
        file: held.path.clone(),
        unfold: asked.unfold,
        seam: asked.kind == Kind::Write,
        slots,
    });
}

// The crate a written file belongs to, and the name that crate calls it.
fn home(file: &super::File) -> Option<(std::path::PathBuf, String)> {
    if let Some(checker) = lang::checker(&file.path) {
        let root = (checker.unit)(&file.path)?;
        let shown = (checker.shown)(&root, &file.path);
        return Some((root, shown));
    }
    let support = lang::tests(&file.path)?;
    let root = (support.unit)(&file.path)?;
    let shown = crate::server::agent::tools::fs::lang::graph::view::rel(&root, &file.path);
    Some((root, shown))
}
