// One file's landing: every change on it judged in the snapshot's own coordinates, syntax-gated via the language's parser, then written once.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use super::super::lang::{self, Parser, verdict::Outcome};
use super::super::text::{self, Eol};
use super::edit::{Patch, Why, apply, landings, settle_overlaps};
use super::{Change, Landed};
use crate::platform::stop::Stop;
use crate::server::agent::tools::workspace::write_atomic;

// What one landing reads: the snapshot, the ending its write puts back, and everything asked of it.
pub(crate) struct Draft<'a> {
    pub(crate) path: &'a Path,
    pub(crate) text: &'a str,
    pub(crate) raw: &'a str,
    pub(crate) eol: Eol,
    pub(crate) changes: &'a [Change],
    pub(crate) stop: &'a Arc<Stop>,
    pub(crate) lang_support: bool,
}

// Every change judged and the survivors written once; `Ok(None)` = the turn was stopped before the write.
pub(crate) fn land(draft: &Draft<'_>) -> Result<Option<Landed>> {
    let mut landed = Landed {
        base: draft.text.to_string(),
        shown: draft.raw.to_string(),
        written: None,
        spots: vec![None; draft.changes.len()],
        why: vec![None; draft.changes.len()],
    };
    // A whole-file write takes the file over: the last one sent wins, and nothing else lands on it.
    if let Some(winner) = draft
        .changes
        .iter()
        .rposition(|change| matches!(change, Change::Write { .. }))
    {
        whole(draft, winner, &mut landed)?;
        return Ok(Some(landed));
    }
    let mut order: Vec<usize> = Vec::new();
    let mut patches: Vec<Patch> = Vec::new();
    for (at, change) in draft.changes.iter().enumerate() {
        if let Change::Patch { patch, .. } = change {
            order.push(at);
            patches.push(patch.clone());
        }
    }
    if patches.is_empty() {
        return Ok(Some(landed));
    }
    let (mut kept, dropped) = settle_overlaps(&patches);
    for (at, said) in dropped {
        landed.why[order[at]] = Some(said);
    }
    let mut picked: Vec<Patch> = kept.iter().map(|at| patches[*at].clone()).collect();
    if draft.lang_support
        && let Some(parse) = lang::parse(draft.path)
        && !picked.is_empty()
    {
        let Some(blamed) = syntax_gate(draft.text, &picked, parse, draft.path, draft.stop) else {
            return Ok(None);
        };
        if !blamed.is_empty() {
            let mut faulted: Vec<Option<String>> = vec![None; picked.len()];
            for (at, said) in blamed {
                faulted[at] = Some(said);
            }
            let mut kept_next: Vec<usize> = Vec::with_capacity(picked.len());
            let mut picked_next: Vec<Patch> = Vec::with_capacity(picked.len());
            for ((at, patch), said) in kept.into_iter().zip(picked).zip(faulted) {
                match said {
                    Some(said) => landed.why[order[at]] = Some(Why::Unparsed(said)),
                    None => {
                        kept_next.push(at);
                        picked_next.push(patch);
                    }
                }
            }
            kept = kept_next;
            picked = picked_next;
        }
    }
    if picked.is_empty() {
        return Ok(Some(landed));
    }
    let borrowed: Vec<&Patch> = picked.iter().collect();
    let text = apply(draft.text, &borrowed);
    let spots = landings(&text, &picked);
    for (place, at) in kept.iter().enumerate() {
        landed.spots[order[*at]] = Some(spots[place]);
    }
    if text != draft.text {
        let shown = draft.eol.write(&text);
        write_atomic(draft.path, &shown)?;
        landed.shown = shown;
        landed.written = Some(text);
    }
    Ok(Some(landed))
}

// Dry-run syntax gate: try the merged text once; if it fails to parse, isolate the offending patch(es). `None` = stopped.
fn syntax_gate(
    base: &str,
    patches: &[Patch],
    parser: Parser,
    path: &Path,
    stop: &Arc<Stop>,
) -> Option<Vec<(usize, String)>> {
    let refs: Vec<&Patch> = patches.iter().collect();
    let drafted = apply(base, &refs);
    match parser(&drafted, path, stop) {
        Outcome::Parsed | Outcome::Skipped(_) => Some(Vec::new()),
        Outcome::Stopped => None,
        Outcome::Unparsed(why) => {
            if patches.len() == 1 {
                return Some(vec![(0, why.message)]);
            }
            let mut out = Vec::new();
            for (at, patch) in patches.iter().enumerate() {
                let trial = apply(base, &[patch]);
                match parser(&trial, path, stop) {
                    Outcome::Unparsed(why) => out.push((at, why.message)),
                    Outcome::Stopped => return None,
                    Outcome::Parsed | Outcome::Skipped(_) => {}
                }
            }
            if out.is_empty() {
                // Every patch parsed alone but their combination failed; refuse all rather than landing a broken merge.
                return Some(
                    (0..patches.len())
                        .map(|at| (at, why.message.clone()))
                        .collect(),
                );
            }
            Some(out)
        }
    }
}

// The one change that replaces a file whole: it lands as it came, whatever the parser says.
fn whole(draft: &Draft<'_>, winner: usize, landed: &mut Landed) -> Result<()> {
    let Change::Write { text, .. } = &draft.changes[winner] else {
        unreachable!("the position was found by its own kind");
    };
    landed.spots[winner] = Some((1, text::lines_of(text).len().max(1)));
    for (at, change) in draft.changes.iter().enumerate() {
        if at == winner {
            continue;
        }
        let why = match change {
            Change::Write { .. } => {
                Why::Shadowed("a later write of this file replaced the whole file".to_string())
            }
            Change::Patch { .. } => {
                Why::Shadowed("a write of this file replaced the whole file".to_string())
            }
        };
        landed.why[at] = Some(why);
    }
    let shown = draft.eol.write(text);
    if shown != draft.raw {
        write_atomic(draft.path, &shown)?;
        landed.shown = shown;
        landed.written = Some(text.clone());
    }
    Ok(())
}
