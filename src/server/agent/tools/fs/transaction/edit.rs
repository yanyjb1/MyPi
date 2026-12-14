// One change: the lines it takes, the lines it puts in their place, and the snapshot it lands on.

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::lang::Table;
use super::super::text;
use super::expand::{self, Library};
use crate::server::agent::tools::spec::Item;
use crate::server::agent::tools::summary;

// One change, measured in the snapshot it was written against.
#[derive(Debug, Clone)]
pub(crate) struct Edit {
    // Which item of its own call's `edits`, 1-based.
    pub index: usize,

    // The first line it takes, 0-based.
    pub start: usize,

    // One past the last line it takes, 0-based; always above `start`, since a range replaces at least one line.
    pub end: usize,

    // The lines that stand in the range's place.
    pub block: Vec<String>,

    // A range a cut macro asked to be removed; carries no `new` of its own.
    pub cut: bool,

    // The words the `start` line must open with, if the model gave them: a drift check.
    pub expect_start: String,

    // The words the `end` line must open with, if any: a drift check.
    pub expect_end: String,
}

// One `edits[k]` read: its own change, the cuts that take lines out of this same file, and the cuts that take them out of another.
pub(crate) struct Reading {
    pub(crate) edit: Edit,
    pub(crate) own_cuts: Vec<Edit>,
    pub(crate) foreign: Vec<(usize, Edit)>,
}

impl Edit {
    // The lines it takes, as the snapshot holds them.
    pub(crate) fn taken<'a>(&self, lines: &'a [String]) -> &'a [String] {
        &lines[self.start.min(lines.len())..self.end.min(lines.len())]
    }
}

// One `edits[k]` of one call, read against its file's snapshot. Every macro is filled from the batch's snapshots: a copy becomes those lines, a cut does the same and asks for them to be taken away, and a cut naming another file lands as a change there.
pub(crate) fn read(
    item: &Item,
    index: usize,
    base: &[&str],
    own: usize,
    library: &dyn Library,
) -> Result<Reading> {
    let total = base.len();
    let (start, expect_start) = item.axis("start")?;
    let (end, expect_end) = item.axis("end")?;
    anyhow::ensure!(
        start <= total,
        "`{}.start` is {start}, past the last line: the file has {total} lines",
        item.label()
    );
    anyhow::ensure!(
        end <= total,
        "`{}.end` is {end}, past the last line: the file has {total} lines",
        item.label()
    );
    // A range replaces whole lines, so it always takes at least one: there is no position between two lines.
    anyhow::ensure!(
        start <= end,
        "`{}.end` is {end}, above its own `start` ({start}): a range names the lines it replaces",
        item.label()
    );
    let piece = expand::expand(&item.text("new")?, Some(own), library);
    if let Some(said) = piece.error {
        anyhow::bail!("`{}.new`: {said}", item.label());
    }
    let mut reading = Reading {
        edit: Edit {
            index,
            start: start - 1,
            end,
            block: text::lines_of(&piece.text),
            cut: false,
            expect_start,
            expect_end,
        },
        own_cuts: Vec::new(),
        foreign: Vec::new(),
    };
    for cut in piece.cuts {
        let taken = Edit {
            index,
            start: cut.first - 1,
            end: cut.last,
            block: Vec::new(),
            cut: true,
            expect_start: String::new(),
            expect_end: String::new(),
        };
        if cut.file == own {
            anyhow::ensure!(
                !(taken.start < reading.edit.end && reading.edit.start < taken.end),
                "`{}.new` cuts {first}..{last} of this file, which its own range already takes; a cut belongs to another edit",
                item.label(),
                first = cut.first,
                last = cut.last
            );
            reading.own_cuts.push(taken);
        } else {
            reading.foreign.push((cut.file, taken));
        }
    }
    Ok(reading)
}

// One call's items read against the snapshot: each item's ranges, or why that item alone was left out. Lines of this file may be cut once per call: two macros cutting into one another is the model contradicting itself.
pub(crate) fn call_edits(
    items: &[Item],
    base: &[&str],
    own: usize,
    library: &dyn Library,
) -> Vec<Result<Reading>> {
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let reading = read(item, index + 1, base, own, library)?;
            let clash = reading.own_cuts.iter().any(|edit| {
                cuts.iter()
                    .any(|(first, last)| edit.start < *last && *first < edit.end)
            });
            anyhow::ensure!(
                !clash,
                "two `CUT` macros of this call cut overlapping lines; a range may be cut once"
            );
            cuts.extend(reading.own_cuts.iter().map(|edit| (edit.start, edit.end)));
            Ok(reading)
        })
        .collect()
}

// Whether `line` opens with the words `expect`, compared as a flat prefix: the model walks the line from its front and everything it sent must match there, in order; it may stop short of the whole line, so `pub fn myfunc` confirms `pub fn myfunc() -> Result<()> {`.
pub(crate) fn opens(line: &str, expect: &str) -> bool {
    summary::flat(line).starts_with(&summary::flat(expect))
}

// Why one edit was left out: it lost to an accepted edit, its own anchor reads otherwise, its block does not parse, or the file it stands on was refused whole.
#[derive(Clone)]
pub(crate) enum Why {
    Overlap,
    Mismatch(String),
    Unparsed(String),
    Shadowed(String),
}

// Whether two changes fight over the same lines. A range owns every line it names, so two ranges fight when their spans overlap at all.
pub(crate) fn collide(a: &Edit, b: &Edit) -> bool {
    a.start < b.end && b.start < a.end
}

// The snapshot with every change in place, applied from the bottom up so the lines above keep their numbers while they are still being used.
pub(crate) fn spliced(text: &str, edits: &[&Edit]) -> String {
    let mut out = text::lines_of(text);
    let mut ordered: Vec<&&Edit> = edits.iter().collect();
    ordered.sort_by_key(|edit| edit.start);
    for edit in ordered.iter().rev() {
        out.splice(edit.start..edit.end, edit.block.iter().cloned());
    }
    let mut joined = out.join("\n");
    if text.ends_with('\n') && !joined.is_empty() {
        joined.push('\n');
    }
    joined
}

// Each change's shift sums the deltas above it; places are written back in handed-over order.
pub(crate) fn shifted(edits: &[Edit]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..edits.len()).collect();
    order.sort_by_key(|at| edits[*at].start);
    let mut out = vec![(0, 0); edits.len()];
    let mut shift: isize = 0;
    for at in order {
        let edit = &edits[at];
        let first = (edit.start as isize + shift).max(0) as usize + 1;
        out[at] = (first, first + edit.block.len() - 1);
        shift += edit.block.len() as isize - (edit.end - edit.start) as isize;
    }
    out
}

// `12-14` or `12`, 1-based, ascending.
pub(crate) fn parse_range(text: &str) -> Result<(usize, usize)> {
    let text = text.trim();
    let (from, to) = match text.split_once('-') {
        Some((from, to)) => (from.trim(), to.trim()),
        None => (text, text),
    };
    let number = |raw: &str| -> Result<usize> {
        raw.parse::<usize>()
            .map_err(|_| anyhow!("`range` must be `12-14` or `12`; got `{text}`"))
    };
    Ok((number(from)?, number(to)?))
}

// Why an edit must be left out: one of its named lines is not what the model's words say it is.
pub(crate) fn drift(edit: &Edit, base: &[impl AsRef<str>]) -> Option<String> {
    // A range a macro cuts carries no words of its own: the model wrote a macro, not an anchor.
    if edit.cut {
        return None;
    }
    if let Some(msg) = miss_at(edit.start, &edit.expect_start, base) {
        return Some(msg);
    }
    // A one-line range names that line once: its `start` has confirmed it already.
    if edit.end > edit.start + 1
        && let Some(msg) = miss_at(edit.end - 1, &edit.expect_end, base)
    {
        return Some(msg);
    }
    None
}

// The line one anchor names, refused: what it actually reads, against what the model gave.
fn miss_at(idx: usize, expect: &str, base: &[impl AsRef<str>]) -> Option<String> {
    let Some(actual) = base.get(idx).map(AsRef::as_ref) else {
        return Some(format!(
            "MISMATCH: line {} does not exist: the file has {} lines",
            idx + 1,
            base.len()
        ));
    };
    let shown: String = actual.trim().chars().take(120).collect();
    if expect.is_empty() {
        // A blank line has no words to give, so a bare number may name it and nothing else.
        if shown.is_empty() {
            return None;
        }
        let hint: String = shown.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        return Some(format!(
            "MISMATCH: line {} is non-blank (`{shown}`); bare line numbers are only for blank lines, name it with its opening words (e.g. `{} {hint}`)",
            idx + 1,
            idx + 1
        ));
    }
    if opens(actual, expect) {
        return None;
    }
    Some(format!(
        "MISMATCH: line {} reads `{shown}`, not `{}`",
        idx + 1,
        summary::flat(expect)
    ))
}

// Which edits may run and which are refused: the kept positions, then each refused one with its reason. A later edit that fights an accepted one loses, whichever call sent it; the rest of the batch lands.
pub(crate) fn settle_overlaps(edits: &[Edit], base: &[&str]) -> (Vec<usize>, Vec<(usize, Why)>) {
    let mut kept: Vec<usize> = Vec::new();
    let mut dropped: Vec<(usize, Why)> = Vec::new();
    for at in 0..edits.len() {
        if kept.iter().any(|held| collide(&edits[*held], &edits[at])) {
            dropped.push((at, Why::Overlap));
        } else if let Some(why) = drift(&edits[at], base) {
            dropped.push((at, Why::Mismatch(why)));
        } else {
            kept.push(at);
        }
    }
    (kept, dropped)
}

// Replace whole lines by 1-based number: `from..=to` becomes `new`, any number of lines.
pub(crate) fn mass_text(
    text: &str,
    table: &Table,
    path: &std::path::Path,
    from: usize,
    to: usize,
    new: &str,
) -> Result<(String, Value, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    anyhow::ensure!(from >= 1, "`range` is 1-based; got {from}");
    anyhow::ensure!(from <= to, "`range` must count upwards; got {from}-{to}");
    anyhow::ensure!(
        to <= total,
        "line {to} does not exist; file has {total} lines"
    );
    let one = Edit {
        index: 1,
        start: from - 1,
        end: to,
        block: text::lines_of(new),
        cut: false,
        expect_start: String::new(),
        expect_end: String::new(),
    };
    let updated = spliced(text, &[&one]);
    let old_text = lines[from - 1..to].join("\n");
    let mut memo = text::context(table, text, from, to - from + 1, path);
    memo["atLine"] = json!(from);
    memo["old"] = json!(old_text);
    Ok((
        updated,
        memo,
        text::receipt(
            from,
            to - from + 1,
            one.block.len(),
            total - (to - from + 1) + one.block.len(),
        ),
    ))
}
