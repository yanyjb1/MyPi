// How a batch's write and splice calls become one file transaction: every file gathered, each snapshot taken before anything lands, each call's items placed on its own file.

use std::path::PathBuf;

use anyhow::Result;

use super::edit;
use super::expand;
use super::{Asked, Change, Kind, Plan, Slice, snapshot};
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::registry;
use crate::server::agent::tools::spec::Args;
use crate::server::agent::tools::workspace::Workspace;

// The whole batch's plan over the files its write and splice calls touch.
pub(crate) fn prepare(env: &Env) -> Plan {
    let mut plan = Plan::default();
    let mut reading: Vec<(String, Kind, PathBuf, Result<Args>)> = Vec::new();

    // Every write and splice call of the batch, its target resolved, in arrival order.
    for call in &env.batch {
        let Some(tool) = registry::spec(&call.name) else {
            continue;
        };
        let kind = match call.name.as_str() {
            "write" => Kind::Write,
            "splice" => Kind::Splice,
            "edit" => Kind::Edit,
            _ => continue,
        };
        let args = Args::fill(tool.params, &call.args);
        // A deletion and a queued commit are the write tool's own words: they never become a file's text.
        if kind == Kind::Write && skip(env, &args) {
            continue;
        }
        let target = match &args {
            Ok(args) => target_of(&env.workspace, kind, args).map_err(|e| format!("{e:#}")),
            Err(e) => Err(format!("{e:#}")),
        };
        match target {
            Ok(path) => reading.push((call.call_id.clone(), kind, path, args)),
            Err(said) => {
                plan.asked.insert(
                    call.call_id.clone(),
                    Asked {
                        file: None,
                        kind,
                        items: Vec::new(),
                        why: Some(said),
                        unfold: false,
                    },
                );
            }
        }
    }
    if reading.is_empty() {
        return plan;
    }

    // Every file the batch names, its snapshot taken once, in the order the batch first names it.
    for (_, _, path, args) in &reading {
        row(&mut plan, env, path);
        let Ok(args) = args else {
            continue;
        };
        for source in named(args) {
            if let Ok(path) = env.workspace.resolve(&source, true) {
                row(&mut plan, env, &path);
            }
        }
    }

    let cwd = env.workspace.cwd();
    for (call_id, kind, path, args) in reading {
        let file = plan.at(&path).expect("every named file has its row");
        let Ok(args) = args else {
            continue;
        };
        let (items, why) = match kind {
            Kind::Splice => splice_items(&mut plan, &cwd, file, &call_id, &args),
            Kind::Edit => exact_items(&mut plan, file, &args),
            Kind::Write => write_items(&mut plan, &cwd, file, &call_id, &args),
        };
        plan.asked.insert(
            call_id,
            Asked {
                file: Some(file),
                kind,
                items,
                why,
                unfold: args.flag(2).unwrap_or(false),
            },
        );
    }
    plan
}

// Whether a write call names a word rather than a file's text: a deletion or a queued commit.
fn skip(env: &Env, args: &Result<Args>) -> bool {
    let Ok(args) = args else {
        return false;
    };
    let (delete_word, _) = super::super::write::content_words();
    let Ok(content) = args.str(1) else {
        return false;
    };
    if content.trim() == delete_word {
        return env.bare_hands();
    }
    let Ok(raw) = args.str(0) else {
        return false;
    };
    match env.workspace.resolve(&raw, false) {
        Ok(path) => super::super::write::is_commit_message(env, &path),
        Err(_) => false,
    }
}

// The file one call names.
fn target_of(workspace: &Workspace, kind: Kind, args: &Args) -> Result<PathBuf> {
    workspace.resolve(&args.str(0)?, kind != Kind::Write)
}

// Every path a call's macros name.
fn named(args: &Args) -> Vec<String> {
    let texts: Vec<String> = match args.objects(1) {
        Ok(items) => items
            .iter()
            .filter_map(|item| item.text("new").ok())
            .collect(),
        Err(_) => args.str(1).ok().into_iter().collect(),
    };
    let mut out: Vec<String> = Vec::new();
    for text in texts {
        for path in expand::paths(&text) {
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

// One file's row, made on first sight with its snapshot.
fn row(plan: &mut Plan, env: &Env, path: &std::path::Path) {
    let path = super::real(path);
    if plan.by_path.contains_key(&path) {
        return;
    }
    let file = snapshot(env, &path);
    plan.by_path.insert(path, plan.files.len());
    plan.files.push(file);
}

// A whole-file write: its text with every macro filled in, and the files its cuts take lines out of.
fn write_items(
    plan: &mut Plan,
    cwd: &std::path::Path,
    file: usize,
    call_id: &str,
    args: &Args,
) -> (Vec<Slice>, Option<String>) {
    let text = match args.str(1) {
        Ok(text) => text,
        Err(e) => return (Vec::new(), Some(format!("{e:#}"))),
    };
    let piece = {
        let library = plan.library(cwd);
        expand::expand(&text, None, &library)
    };
    if let Some(said) = piece.error {
        return (Vec::new(), Some(said));
    }
    let from = plan.files[file].changes.len();
    plan.files[file]
        .changes
        .push(Change::Write { text: piece.text });
    for cut in piece.cuts {
        cut_into(plan, cut.file, call_id, cut.first, cut.last);
    }
    (
        vec![Slice {
            index: 1,
            from,
            to: from + 1,
            why: None,
        }],
        None,
    )
}

// One `edit` call: every `{old, new}` item translated into a unified `Patch` against the snapshot.
fn exact_items(plan: &mut Plan, file: usize, args: &Args) -> (Vec<Slice>, Option<String>) {
    let items = match args.objects(1) {
        Ok(items) if items.is_empty() => {
            return (
                Vec::new(),
                Some("`edits` must name at least one replacement".to_string()),
            );
        }
        Ok(items) => items,
        Err(e) => return (Vec::new(), Some(format!("{e:#}"))),
    };
    let path_label = plan.files[file].path.display().to_string();
    let read = edit::call_exact_edits(&items, &plan.files[file].text, &path_label);
    let mut rows: Vec<Slice> = Vec::with_capacity(read.len());
    for (index, one) in read.into_iter().enumerate() {
        let from = plan.files[file].changes.len();
        let mut why = None;
        match one {
            Ok(patch) => {
                plan.files[file].changes.push(Change::Patch {
                    patch,
                    cut_by: None,
                });
            }
            Err(said) => why = Some(format!("{said:#}")),
        }
        rows.push(Slice {
            index: index + 1,
            from,
            to: plan.files[file].changes.len(),
            why,
        });
    }
    (rows, None)
}

// One splice call: every item translated into unified `Patch`es against the snapshot, with macros filled from batch snapshots.
fn splice_items(
    plan: &mut Plan,
    cwd: &std::path::Path,
    file: usize,
    call_id: &str,
    args: &Args,
) -> (Vec<Slice>, Option<String>) {
    let items = match args.objects(1) {
        Ok(items) if items.is_empty() => {
            return (
                Vec::new(),
                Some("`edits` must name at least one range".to_string()),
            );
        }
        Ok(items) => items,
        Err(e) => return (Vec::new(), Some(format!("{e:#}"))),
    };
    let base_text = plan.files[file].text.clone();
    let base: Vec<&str> = plan.files[file].lines.iter().map(String::as_str).collect();
    let read = {
        let library = plan.library(cwd);
        edit::call_splice_edits(&items, &base_text, &base, file, &library)
    };
    let mut rows: Vec<Slice> = Vec::with_capacity(read.len());
    for (index, one) in read.into_iter().enumerate() {
        let from = plan.files[file].changes.len();
        let mut why = None;
        match one {
            Ok(reading) => {
                plan.files[file].changes.push(Change::Patch {
                    patch: reading.patch,
                    cut_by: None,
                });
                for cut in reading.own_cuts {
                    plan.files[file].changes.push(Change::Patch {
                        patch: cut,
                        cut_by: None,
                    });
                }
                for (source, first, last) in reading.foreign {
                    cut_into(plan, source, call_id, first, last);
                }
            }
            Err(said) => why = Some(format!("{said:#}")),
        }
        rows.push(Slice {
            index: index + 1,
            from,
            to: plan.files[file].changes.len(),
            why,
        });
    }
    (rows, None)
}

// One cut of another file: the lines are taken away from the file they stand in.
fn cut_into(plan: &mut Plan, source: usize, call_id: &str, first: usize, last: usize) {
    let patch = edit::line_patch(1, &plan.files[source].text, first, last, Vec::new(), true, None);
    plan.files[source].changes.push(Change::Patch {
        patch,
        cut_by: Some(call_id.to_string()),
    });
}
