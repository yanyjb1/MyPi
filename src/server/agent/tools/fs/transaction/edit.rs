// Unified replacement unit (`Patch`) plus the two matching translators: line-anchor (`splice`) and exact-text (`edit`).

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::lang::Table;
use super::super::text::{self, Eol};
use super::expand::{self, Library};
use crate::server::agent::tools::spec::Item;
use crate::server::agent::tools::summary;

// One unified replacement in a snapshot: byte span `[start..end)` replaced by `new`.
#[derive(Debug, Clone)]
pub(crate) struct Patch {
    // Which item of its own call's `edits`, 1-based.
    pub(crate) index: usize,
    // Byte span in snapshot `text` (`start <= end <= text.len()`).
    pub(crate) start: usize,
    pub(crate) end: usize,
    // 1-based inclusive line span in snapshot `text`.
    pub(crate) from_line: usize,
    pub(crate) to_line: usize,
    // Replacement text (LF-normalized).
    pub(crate) new: String,
    // Replacement lines for receipt display.
    pub(crate) new_lines: Vec<String>,
    // Whether this patch came from a `@@CUT@@` macro.
    pub(crate) cut: bool,
    // Pre-land anchor drift failure from line-anchor matching, if any.
    pub(crate) mismatch: Option<String>,
}

impl Patch {
    // The original snapshot lines covered by this patch.
    pub(crate) fn taken<'a>(&self, lines: &'a [String]) -> &'a [String] {
        let from = self.from_line.saturating_sub(1).min(lines.len());
        let to = self.to_line.min(lines.len()).max(from);
        &lines[from..to]
    }
}

// One `splice` item translated into unified patches: its main patch, same-file cuts, and cross-file cuts.
pub(crate) struct Reading {
    pub(crate) patch: Patch,
    pub(crate) own_cuts: Vec<Patch>,
    pub(crate) foreign: Vec<(usize, usize, usize)>,
}

// Why one patch was left out: it lost to an accepted patch, its anchor drifted, its block did not parse, or the file was refused whole.
#[derive(Clone)]
pub(crate) enum Why {
    Overlap,
    Mismatch(String),
    Unparsed(String),
    Shadowed(String),
}

// Translate a 1-based inclusive line range into a unified `Patch` (used by `splice` and cross-file cuts).
pub(crate) fn line_patch(
    index: usize,
    base_text: &str,
    from_line: usize,
    to_line: usize,
    new_lines: Vec<String>,
    cut: bool,
    mismatch: Option<String>,
) -> Patch {
    let delete_whole = new_lines.is_empty();
    let (start, end) = line_span_bytes(base_text, from_line, to_line, delete_whole);
    let new = new_lines.join("\n");
    Patch {
        index,
        start,
        end,
        from_line,
        to_line,
        new,
        new_lines,
        cut,
        mismatch,
    }
}

// Translate one exact-match `{old, new}` item (with macros) into unified `Patch`es against `base_text`.
pub(crate) fn read_exact(
    item: &Item,
    index: usize,
    base_text: &str,
    path_label: &str,
    own: usize,
    library: &dyn Library,
) -> Result<Reading> {
    let raw_old = item.text("old")?;
    let raw_new = item.text("new")?;
    let old = Eol::Crlf.plain(&raw_old);
    let new = Eol::Crlf.plain(&raw_new);
    anyhow::ensure!(!old.is_empty(), "`{}.old` must not be empty", item.label());

    let (start, end, from_line, to_line) = match base_text.matches(old.as_ref()).count() {
        0 => anyhow::bail!(
            "`{}.old` not found in `{path_label}` (check whitespace/indentation or re-read the file)",
            item.label()
        ),
        1 => {
            let start = base_text
                .find(old.as_ref())
                .expect("count == 1 checked above");
            let end = start + old.len();
            let from_line = text::line_of(base_text, start);
            let old_lines = text::lines_of(&old).len().max(1);
            (start, end, from_line, from_line + old_lines - 1)
        }
        n => anyhow::bail!(
            "`{}.old` appears {n} times in `{path_label}`; include more surrounding lines to make it unique",
            item.label()
        ),
    };

    let piece = expand::expand(&new, Some(own), library);
    if let Some(said) = piece.error {
        anyhow::bail!("`{}.new`: {said}", item.label());
    }
    let new_lines = text::lines_of(&piece.text);
    let patch = Patch {
        index,
        start,
        end,
        from_line,
        to_line,
        new: piece.text,
        new_lines,
        cut: false,
        mismatch: None,
    };
    attach_cuts(item, index, base_text, patch, piece.cuts, own)
}

// Translate all `edits` items of an `edit` call into unified `Patch`es.
pub(crate) fn call_exact_edits(
    items: &[Item],
    base_text: &str,
    path_label: &str,
    own: usize,
    library: &dyn Library,
) -> Vec<Result<Reading>> {
    collect_call_readings(items, |index, item| {
        read_exact(item, index, base_text, path_label, own, library)
    })
}

// Translate one `splice` item (1-based line anchors + macros) into unified `Patch`es.
pub(crate) fn read_splice(
    item: &Item,
    index: usize,
    base_text: &str,
    base_lines: &[&str],
    own: usize,
    library: &dyn Library,
) -> Result<Reading> {
    let total = base_lines.len();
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
    anyhow::ensure!(
        start <= end,
        "`{}.end` is {end}, above its own `start` ({start}): a range names the lines it replaces",
        item.label()
    );
    let piece = expand::expand(&item.text("new")?, Some(own), library);
    if let Some(said) = piece.error {
        anyhow::bail!("`{}.new`: {said}", item.label());
    }
    let mismatch = drift(start, end, &expect_start, &expect_end, base_lines);
    let patch = line_patch(
        index,
        base_text,
        start,
        end,
        text::lines_of(&piece.text),
        false,
        mismatch,
    );
    attach_cuts(item, index, base_text, patch, piece.cuts, own)
}

// Translate all `edits` items of a `splice` call into unified `Patch`es.
pub(crate) fn call_splice_edits(
    items: &[Item],
    base_text: &str,
    base_lines: &[&str],
    own: usize,
    library: &dyn Library,
) -> Vec<Result<Reading>> {
    collect_call_readings(items, |index, item| {
        read_splice(item, index, base_text, base_lines, own, library)
    })
}

// Split expanded `@@CUT@@` macros into same-file delete patches and cross-file cut records.
fn attach_cuts(
    item: &Item,
    index: usize,
    base_text: &str,
    patch: Patch,
    cuts: Vec<expand::Cut>,
    own: usize,
) -> Result<Reading> {
    let mut reading = Reading {
        patch,
        own_cuts: Vec::new(),
        foreign: Vec::new(),
    };
    for cut in cuts {
        if cut.file == own {
            anyhow::ensure!(
                !(cut.first <= reading.patch.to_line && reading.patch.from_line <= cut.last),
                "`{}.new` cuts {first}..{last} of this file, which its own range already takes; a cut belongs to another edit",
                item.label(),
                first = cut.first,
                last = cut.last
            );
            reading.own_cuts.push(line_patch(
                index,
                base_text,
                cut.first,
                cut.last,
                Vec::new(),
                true,
                None,
            ));
        } else {
            reading.foreign.push((cut.file, cut.first, cut.last));
        }
    }
    Ok(reading)
}

// Run one call's item translator and reject overlapping same-file `@@CUT@@` macros within the same call.
fn collect_call_readings(
    items: &[Item],
    mut read_one: impl FnMut(usize, &Item) -> Result<Reading>,
) -> Vec<Result<Reading>> {
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let reading = read_one(index + 1, item)?;
            let clash = reading.own_cuts.iter().any(|patch| {
                cuts.iter()
                    .any(|(first, last)| patch.from_line <= *last && *first <= patch.to_line)
            });
            anyhow::ensure!(
                !clash,
                "two `CUT` macros of this call cut overlapping lines; a range may be cut once"
            );
            cuts.extend(
                reading
                    .own_cuts
                    .iter()
                    .map(|patch| (patch.from_line, patch.to_line)),
            );
            Ok(reading)
        })
        .collect()
}

// Whether two patches fight over overlapping byte spans.
pub(crate) fn collide(a: &Patch, b: &Patch) -> bool {
    a.start < b.end && b.start < a.end
}

// Arbitrate overlaps and pre-land mismatches; earlier accepted patches win.
pub(crate) fn settle_overlaps(patches: &[Patch]) -> (Vec<usize>, Vec<(usize, Why)>) {
    let mut kept: Vec<usize> = Vec::new();
    let mut dropped: Vec<(usize, Why)> = Vec::new();
    for at in 0..patches.len() {
        if kept
            .iter()
            .any(|held| collide(&patches[*held], &patches[at]))
        {
            dropped.push((at, Why::Overlap));
        } else if let Some(why) = &patches[at].mismatch {
            dropped.push((at, Why::Mismatch(why.clone())));
        } else {
            kept.push(at);
        }
    }
    (kept, dropped)
}

// Apply non-overlapping patches to `base` from bottom to top.
pub(crate) fn apply(base: &str, patches: &[&Patch]) -> String {
    let mut out = base.to_string();
    let mut ordered: Vec<&&Patch> = patches.iter().collect();
    ordered.sort_by_key(|patch| patch.start);
    let deleted_eof = ordered
        .iter()
        .any(|patch| patch.end == base.len() && patch.new.is_empty());
    for patch in ordered.iter().rev() {
        out.replace_range(patch.start..patch.end, &patch.new);
    }
    if deleted_eof && !base.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

// Compute each surviving patch's 1-based `(first, last)` line span in `merged`.
pub(crate) fn landings(base: &str, merged: &str, patches: &[Patch]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..patches.len()).collect();
    order.sort_by_key(|at| patches[*at].start);
    let mut out = vec![(0, 0); patches.len()];
    let mut shift: isize = 0;
    for at in order {
        let patch = &patches[at];
        let start = (patch.start as isize + shift).max(0) as usize;
        let first = text::line_of(merged, start.min(merged.len()));
        let last = if patch.new.is_empty() {
            first.saturating_sub(1).max(1)
        } else {
            first + patch.new_lines.len().saturating_sub(1)
        };
        out[at] = (first, last);
        shift += patch.new.len() as isize - (patch.end - patch.start) as isize;
    }
    let _ = base;
    out
}

// Map a 1-based inclusive line span in LF-normalized `text` to a byte span `[start..end)`.
fn line_span_bytes(
    text: &str,
    from_line: usize,
    to_line: usize,
    delete_whole: bool,
) -> (usize, usize) {
    let mut line = 1usize;
    let mut line_start = 0usize;
    let mut start = text.len();
    let mut end = text.len();
    let mut after_nl = text.len();
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at <= bytes.len() {
        let is_end = at == bytes.len();
        if is_end || bytes[at] == b'\n' {
            if line == from_line {
                start = line_start;
            }
            if line == to_line {
                end = at;
                after_nl = if is_end { at } else { at + 1 };
                break;
            }
            line += 1;
            line_start = at + 1;
        }
        at += 1;
    }
    if delete_whole {
        (start, after_nl)
    } else {
        (start, end)
    }
}

// Whether `line` opens with the words `expect`, compared as a flat prefix.
pub(crate) fn opens(line: &str, expect: &str) -> bool {
    summary::flat(line).starts_with(&summary::flat(expect))
}

fn drift(
    start: usize,
    end: usize,
    expect_start: &str,
    expect_end: &str,
    base: &[&str],
) -> Option<String> {
    if let Some(msg) = miss_at(start - 1, expect_start, base) {
        return Some(msg);
    }
    if end > start
        && let Some(msg) = miss_at(end - 1, expect_end, base)
    {
        return Some(msg);
    }
    None
}

fn miss_at(idx: usize, expect: &str, base: &[&str]) -> Option<String> {
    let Some(actual) = base.get(idx).copied() else {
        return Some(format!(
            "MISMATCH: line {} does not exist: the file has {} lines",
            idx + 1,
            base.len()
        ));
    };
    let shown: String = actual.trim().chars().take(120).collect();
    if expect.is_empty() {
        if shown.is_empty() {
            return None;
        }
        let hint: String = shown
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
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

// `12-14` or `12`, 1-based, ascending (used by subagent `final`).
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

// Replace whole lines by 1-based number: `from..=to` becomes `new` (used by subagent `final`).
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
    let patch = line_patch(1, text, from, to, text::lines_of(new), false, None);
    let updated = apply(text, &[&patch]);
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
            patch.new_lines.len(),
            total - (to - from + 1) + patch.new_lines.len(),
        ),
    ))
}
