// One file's landing: every change on it judged in the snapshot's own coordinates, syntax-gated via the language's parser, then written once.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use super::super::lang::{self, Parser, verdict::Outcome};
use super::super::text::{self, Eol};
use super::edit::{Edit, Why, settle_overlaps, shifted, spliced};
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
    let mut edits: Vec<Edit> = Vec::new();
    for (at, change) in draft.changes.iter().enumerate() {
        if let Change::Line { edit, .. } = change {
            order.push(at);
            edits.push(edit.clone());
        }
    }
    if edits.is_empty() {
        return Ok(Some(landed));
    }
    let refs: Vec<&str> = draft.text.lines().collect();
    let (mut kept, dropped) = settle_overlaps(&edits, &refs);
    for (at, said) in dropped {
        landed.why[order[at]] = Some(said);
    }
    if draft.lang_support
        && let Some(parse) = lang::parse(draft.path)
        && !kept.is_empty()
    {
        let picked: Vec<Edit> = kept.iter().map(|at| edits[*at].clone()).collect();
        let Some(blamed) = syntax_gate(draft.text, &picked, parse, draft.path, draft.stop) else {
            return Ok(None);
        };
        if !blamed.is_empty() {
            let mut faulted: Vec<Option<String>> = vec![None; picked.len()];
            for (at, said) in blamed {
                faulted[at] = Some(said);
            }
            let mut survivors: Vec<usize> = Vec::with_capacity(picked.len());
            for (at, said) in faulted.into_iter().enumerate() {
                match said {
                    Some(said) => landed.why[order[kept[at]]] = Some(Why::Unparsed(said)),
                    None => survivors.push(kept[at]),
                }
            }
            kept = survivors;
        }
    }
    let picked: Vec<Edit> = kept.iter().map(|at| edits[*at].clone()).collect();
    let landings = shifted(&picked);
    for (place, at) in kept.iter().enumerate() {
        landed.spots[order[*at]] = Some(landings[place]);
    }
    if picked.is_empty() {
        return Ok(Some(landed));
    }
    let borrowed: Vec<&Edit> = picked.iter().collect();
    let text = spliced(draft.text, &borrowed);
    if text != draft.text {
        let shown = draft.eol.write(&text);
        write_atomic(draft.path, &shown)?;
        landed.shown = shown;
        landed.written = Some(text);
    }
    Ok(Some(landed))
}

// Dry-run syntax gate: try the merged text once; if it fails to parse, isolate the offending block(s). `None` = stopped.
fn syntax_gate(
    base: &str,
    edits: &[Edit],
    parser: Parser,
    path: &Path,
    stop: &Arc<Stop>,
) -> Option<Vec<(usize, String)>> {
    let refs: Vec<&Edit> = edits.iter().collect();
    let drafted = spliced(base, &refs);
    match parser(&drafted, path, stop) {
        Outcome::Parsed | Outcome::Skipped(_) => Some(Vec::new()),
        Outcome::Stopped => None,
        Outcome::Unparsed(why) => {
            if edits.len() == 1 {
                return Some(vec![(0, why.message)]);
            }
            let mut out = Vec::new();
            for (at, change) in edits.iter().enumerate() {
                let trial = spliced(base, &[change]);
                match parser(&trial, path, stop) {
                    Outcome::Unparsed(why) => out.push((at, why.message)),
                    Outcome::Stopped => return None,
                    Outcome::Parsed | Outcome::Skipped(_) => {}
                }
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
            Change::Line { .. } => {
                Why::Shadowed("a write of this file replaced the whole file".to_string())
            }
        };
        landed.why[at] = Some(why);
    }
    let shown = draft.eol.write(text);
    if shown != draft.raw {
        write_atomic(draft.path, &shown)?;
    }
    landed.shown = shown;
    landed.written = Some(text.clone());
    Ok(())
}
