// edit and splice: the call as it streams, then the item around the change with its diff.

use std::ops::Range;

use ratatui::style::Modifier;
use serde_json::Value;

use super::super::super::Val;
use super::super::super::row::{Ink, Lead, Row, Run};
use super::super::super::spans::Spans;
use super::{
    Args, Body, GUTTER_MIN, Section, ToolBlock, ToolOutcome, ToolRenderer, body, gutter,
    indentation, path_of,
};
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::theme::fixed;

const ERROR: &str = "!ERROR:";
const WARN: &str = "!WARN";

pub(crate) struct Edit;

impl ToolRenderer for Edit {
    fn path(&self, b: &ToolBlock<'_>) -> Option<String> {
        path_of(b)
    }

    fn meta(&self, b: &ToolBlock<'_>) -> Vec<String> {
        let Some(o) = b.result.as_ref() else {
            return Vec::new();
        };
        let (mut errs, mut warns) = (0usize, 0usize);
        for (err, _) in notices(o.text) {
            if err {
                errs += 1;
            } else {
                warns += 1;
            }
        }
        [(errs, "1 error", "errors"), (warns, "1 warn", "warns")]
            .into_iter()
            .filter_map(|(count, one, many)| match count {
                0 => None,
                1 => Some(one.to_string()),
                n => Some(format!("{n} {many}")),
            })
            .collect()
    }

    // Both `splice` and `edit` name the file they write and nothing else: the change itself is the body.
    fn quiet(&self, b: &ToolBlock<'_>) -> bool {
        b.name == "splice" || b.name == "edit"
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        if b.result.is_some() {
            return Vec::new();
        }
        streaming(b)
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        Section::one(edit_result(b, o))
    }
}

// One line of a diff: what it is, the file line it stands on, and its text.
struct Diff {
    sign: Sign,
    at: Option<usize>,
    text: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Sign {
    Same,
    Gone,
    Came,
}

impl Diff {
    fn seam() -> Diff {
        Diff {
            sign: Sign::Same,
            at: None,
            text: "…".to_string(),
        }
    }
}

// The call as it arrives: the text going, then the text coming; batched ranges are told apart by an ellipsis.
fn streaming(b: &ToolBlock<'_>) -> Vec<Row> {
    let items = b.args.items("edits");
    if !items.is_empty() {
        let mut rows = Vec::new();
        for (at, item) in items.iter().enumerate() {
            if at > 0 {
                rows.push(seam());
            }
            if let Some(old) = item.opt_str("old").filter(|text| !text.is_empty()) {
                push_text(&mut rows, '-', old, None);
            }
            if let Some(text) = item.opt_str("new") {
                push_text(&mut rows, '+', text, None);
            }
        }
        if !rows.is_empty() {
            return rows;
        }
    }
    let old = b.args.text("old").filter(|text| !text.is_empty());
    let new = b.args.text("new").filter(|text| !text.is_empty());
    let runs = old
        .as_deref()
        .zip(new.as_deref())
        .and_then(|(o, n)| pair_runs(o, n));
    let mut out = Vec::new();
    if let Some(old) = old.as_deref() {
        push_text(
            &mut out,
            '-',
            old,
            runs.as_ref().map(|(gone, _)| gone.clone()),
        );
    }
    if let Some(new) = new.as_deref() {
        push_text(&mut out, '+', new, runs.map(|(_, came)| came));
    }
    out
}

// A splice's memo: one segment per range, drawn top to bottom by the line each one names.
fn segments(details: &Value, result_text: &str, syntax: &Syntax) -> Option<Vec<Row>> {
    let mut list: Vec<(&Value, usize, Vec<Diff>)> = details
        .get("segments")?
        .as_array()?
        .iter()
        .map(|seg| {
            let first = usize_of(seg, "fromLine");
            let at_line = usize_of(seg, "atLine");
            let before = side(seg, "before", true, Sign::Same);
            let deletions = side(seg, "old", false, Sign::Gone).unwrap_or_default();
            let insertions = side(seg, "new", false, Sign::Came).unwrap_or_default();
            let after = side(seg, "after", true, Sign::Same);
            let mut diffs = Vec::new();
            let mut next = None;
            if let Some(lines) = before {
                next = lines.last().and_then(|line| line.at).map(|at| at + 1);
                diffs.extend(lines);
            }
            if first > 0 && next.is_some_and(|after| first > after) {
                diffs.push(Diff::seam());
            }
            let last = insertions
                .last()
                .map_or(at_line, |line| line.at.unwrap_or(0));
            diffs.extend(deletions);
            diffs.extend(insertions);
            if let Some(lines) = after {
                if lines
                    .first()
                    .is_some_and(|line| line.at.is_some_and(|at| at > last))
                {
                    diffs.push(Diff::seam());
                }
                diffs.extend(lines);
            }
            (seg, first, diffs)
        })
        .collect();
    if list.is_empty() {
        return None;
    }
    list.sort_by_key(|(_, first, _)| *first);
    let mut width = GUTTER_MIN;
    for (seg, first, diffs) in &list {
        for at in [*first, usize_of(seg, "atLine")] {
            width = width.max(at.to_string().len());
        }
        for line in diffs {
            width = width.max(line.at.unwrap_or(0).to_string().len());
        }
    }
    let mut rows: Vec<Row> = Vec::new();
    for (_, warn) in notices(result_text).filter(|(err, _)| !err) {
        rows.push(Row::line(vec![
            Run::fixed(" ╭─[warn] ", fixed::WARN).bold(),
            Run::fixed(warn, fixed::WARN),
        ]));
    }
    for (at, (seg, first, diffs)) in list.into_iter().enumerate() {
        if at > 0 {
            rows.push(seam());
        }
        let spans = Spans::from_value(Some(seg), syntax);
        let seg_rows = lay(diffs, width, &spans, false);
        let verdict = seg
            .opt_str("error")
            .map(str::trim)
            .filter(|said| !said.is_empty());
        let Some(verdict) = verdict else {
            rows.extend(seg_rows);
            continue;
        };
        let ink = fixed::ERR;
        let loc = segment_loc(seg, first);
        let header = if loc.is_empty() {
            " ╭─[error] ".to_string()
        } else {
            format!(" ╭─[error · {loc}] ")
        };
        rows.push(Row::line(vec![
            Run::fixed(header, ink).bold(),
            Run::fixed(verdict, ink),
        ]));
        for mut row in seg_rows {
            row.runs.insert(0, Run::fixed(" │ ", ink));
            rows.push(row);
        }
        rows.push(Row::line(vec![Run::fixed(
            " ╰────────────────────────────────────────",
            ink,
        )]));
    }
    Some(rows)
}

// One notice the answer marked itself: `!ERROR:` or `!WARN`, and the line it opens.
fn notice(line: &str) -> Option<(bool, &str)> {
    let line = line.trim();
    match line.strip_prefix(ERROR) {
        Some(said) => Some((true, said.trim())),
        None => line.strip_prefix(WARN).map(|said| (false, said.trim())),
    }
}

fn notices(text: &str) -> impl Iterator<Item = (bool, &str)> {
    text.lines().filter_map(notice)
}

fn segment_loc(seg: &Value, first: usize) -> String {
    let edit = seg.u64("edit").map(|n| format!("Edit #{}", n + 1));
    let line = (first > 0).then(|| format!("L{first}"));
    [edit, line]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

// One side of a segment, in file order: `nested` when the side wraps its pairs under `lines`.
fn side(seg: &Value, key: &str, nested: bool, sign: Sign) -> Option<Vec<Diff>> {
    let held = seg.get(key).filter(|value| !value.is_null())?;
    let list = if nested {
        held.get("lines")?.as_array()?
    } else {
        held.as_array()?
    };
    list.iter()
        .map(|pair| {
            let pair = pair.as_array()?;
            Some(Diff {
                sign,
                at: usize::try_from(pair.first()?.as_u64()?).ok(),
                text: pair.get(1)?.as_str()?.to_string(),
            })
        })
        .collect()
}

fn usize_of(seg: &Value, key: &str) -> usize {
    seg.u64(key)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
}

// Text that arrived whole: every line signed, without a number.
fn push_text(out: &mut Vec<Row>, sign: char, text: &str, span: Option<Range<usize>>) {
    for (i, line) in text.lines().enumerate() {
        out.push(diff_row(
            sign,
            None,
            line,
            (i == 0).then(|| span.clone()).flatten(),
            0,
        ));
    }
}

// One diff row: the sign and the number, the indentation, then the text.
fn diff_row(
    sign: char,
    at: Option<usize>,
    text: &str,
    span: Option<Range<usize>>,
    width: usize,
) -> Row {
    let ink = if sign == '-' {
        fixed::DIFF_REMOVED
    } else {
        fixed::DIFF_ADDED
    };
    let mut runs = vec![Run::fixed(gutter(sign, at, width), ink)];
    let (glyphs, body) = indentation(text);
    if !glyphs.is_empty() {
        runs.push(Run::with(glyphs, Some(Ink::Fixed(ink)), Modifier::DIM));
    }
    match span.filter(|span| span.start < span.end && span.end <= body.len()) {
        Some(span) => {
            if span.start > 0 {
                runs.push(Run::fixed(&body[..span.start], ink));
            }
            runs.push(Run::with(
                &body[span.start..span.end],
                Some(Ink::Fixed(ink)),
                Modifier::REVERSED,
            ));
            if span.end < body.len() {
                runs.push(Run::fixed(&body[span.end..], ink));
            }
        }
        None if !body.is_empty() => runs.push(Run::fixed(body, ink)),
        None => {}
    }
    Row::line(runs)
}

// One unchanged line of the item: its old number, and the text painted by its coordinates.
fn context_row(at: usize, text: &str, width: usize, spans: &Spans) -> Row {
    let mut runs = vec![Run::fixed(
        gutter(' ', Some(at), width),
        fixed::DIFF_CONTEXT,
    )];
    for mut run in spans.paint(text, at) {
        run.attrs |= Modifier::DIM;
        runs.push(run);
    }
    Row::line(runs)
}

// Common prefix and suffix lengths of two slices under an equality predicate.
fn common_affix<T>(a: &[T], b: &[T], eq: impl Fn(&T, &T) -> bool) -> (usize, usize) {
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && eq(&a[pre], &b[pre]) {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre
        && suf < b.len() - pre
        && eq(&a[a.len() - 1 - suf], &b[b.len() - 1 - suf])
    {
        suf += 1;
    }
    (pre, suf)
}

// The two single lines' changed runs; the indentation is never part of them.
fn pair_runs(old: &str, new: &str) -> Option<(Range<usize>, Range<usize>)> {
    if old.lines().count() != 1 || new.lines().count() != 1 {
        return None;
    }
    let old = indentation(old.lines().next().unwrap_or_default()).1;
    let new = indentation(new.lines().next().unwrap_or_default()).1;
    if old == new {
        return None;
    }
    let oc: Vec<char> = old.chars().collect();
    let nc: Vec<char> = new.chars().collect();
    let (pre, suf) = common_affix(&oc, &nc, |a, b| a == b);
    let at = |s: &str, ci: usize| s.char_indices().nth(ci).map_or(s.len(), |(b, _)| b);
    Some((
        at(&old, pre)..at(&old, oc.len() - suf),
        at(&new, pre)..at(&new, nc.len() - suf),
    ))
}

fn edit_result(b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Row> {
    if let Some(rows) = o.details.and_then(|one| segments(one, o.text, b.syntax)) {
        return rows;
    }
    if o.ok == Some(false) {
        return o
            .text
            .lines()
            .map(|line| match notice(line) {
                Some((err, said)) => Row::text(
                    Lead::None,
                    said,
                    Some(Ink::Fixed(if err { fixed::ERR } else { fixed::WARN })),
                ),
                None => Row::text(Lead::None, line, Some(Ink::Fixed(fixed::ERR))),
            })
            .collect();
    }
    let at = o
        .details
        .and_then(|d| d.u64("atLine").map(|n| n as usize))
        .or_else(|| range_start(b.args));
    let old = o
        .details
        .and_then(|d| d.opt_str("old").map(str::to_string))
        .or_else(|| b.args.text("old"));
    let excerpt = o.details.and_then(|d| d.get("excerpt")).and_then(|e| {
        let lines = e
            .get("lines")?
            .as_array()?
            .iter()
            .map(|line| line.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()?;
        let gap = e
            .get("gap")?
            .as_array()?
            .iter()
            .map(|one| one.as_u64().map(|n| n as usize))
            .collect::<Option<Vec<_>>>()?;
        Some(gap.into_iter().zip(lines).collect::<Vec<_>>())
    });
    if let Some(before) = excerpt {
        return item_rows(b, at, old, before);
    }
    if at.is_some() || old.is_some() {
        diff_rows(b, at, old)
    } else {
        body(o.text, Body::Out)
    }
}

// The whole item, with only the changed lines signed: everything else is context.
fn item_rows(
    b: &ToolBlock<'_>,
    at: Option<usize>,
    old: Option<String>,
    before: Vec<(usize, String)>,
) -> Vec<Row> {
    let after = rewritten(b, at, &before, old.as_deref());
    let (pre, suf) = common_affix(&before, &after, |a, b| a.1 == b.1);
    let delta = after.len() as isize - before.len() as isize;
    let mut lines: Vec<Diff> = Vec::with_capacity(before.len() + after.len());
    let push = |lines: &mut Vec<Diff>, sign: Sign, at: usize, text: &str| {
        lines.push(Diff {
            sign,
            at: Some(at),
            text: text.to_string(),
        });
    };
    for (at, line) in &before[..pre] {
        push(&mut lines, Sign::Same, *at, line);
    }
    for (at, line) in &before[pre..before.len() - suf] {
        push(&mut lines, Sign::Gone, *at, line);
    }
    for (at, line) in &after[pre..after.len() - suf] {
        push(&mut lines, Sign::Came, *at, line);
    }
    for (at, line) in &before[before.len() - suf..] {
        push(
            &mut lines,
            Sign::Same,
            (*at as isize + delta).max(1) as usize,
            line,
        );
    }
    let spans = Spans::from_value(
        b.result
            .and_then(|o| o.details)
            .and_then(|d| d.get("excerpt")),
        b.syntax,
    );
    lay(lines, GUTTER_MIN, &spans, true)
}

// The item after the call's change, its lines keeping the place the walk gives them.
fn rewritten(
    b: &ToolBlock<'_>,
    at: Option<usize>,
    before: &[(usize, String)],
    old: Option<&str>,
) -> Vec<(usize, String)> {
    let new = b.args.text("new").unwrap_or_default();
    if b.name == "splice" {
        let at = at
            .or_else(|| range_start(b.args))
            .unwrap_or(before.first().map_or(1, |(at, _)| *at));
        let start = before
            .iter()
            .position(|(line, _)| *line >= at)
            .unwrap_or(before.len());
        let removed = old.map_or(0, |text| text.lines().count());
        let opens = before.get(start).map_or(1, |(at, _)| *at);
        let mut out: Vec<(usize, String)> = before[..start].to_vec();
        out.extend(numbered(opens, &new));
        let shift = new.lines().count() as isize - removed as isize;
        out.extend(
            before[(start + removed).min(before.len())..]
                .iter()
                .map(|(at, line)| ((*at as isize + shift).max(1) as usize, line.clone())),
        );
        return out;
    }
    let Some(old) = old else {
        return before.to_vec();
    };
    let flat: String = before
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let text = flat.replacen(old, &new, 1);
    if text == flat {
        before.to_vec()
    } else {
        numbered(before.first().map_or(1, |(at, _)| *at), &text)
    }
}

fn numbered(at: usize, text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .map(|(back, line)| (at + back, line.to_string()))
        .collect()
}

fn range_start(args: &Args<'_>) -> Option<usize> {
    args.text("range")?
        .trim()
        .split('-')
        .next()?
        .trim()
        .parse()
        .ok()
}

// Removed lines, then added ones, each with the line it sat on.
fn diff_rows(b: &ToolBlock<'_>, at: Option<usize>, old: Option<String>) -> Vec<Row> {
    let mut lines: Vec<Diff> = Vec::new();
    let mut shown: Option<usize> = None;
    for (sign, text) in [
        (Sign::Gone, old.unwrap_or_default()),
        (Sign::Came, b.args.text("new").unwrap_or_default()),
    ] {
        if text.is_empty() {
            continue;
        }
        let mut prev: Option<usize> = None;
        for (i, text) in text
            .strip_suffix('\n')
            .unwrap_or(&text)
            .split('\n')
            .enumerate()
        {
            let line_at = at.map(|first| first + i);
            if let (Some(above), Some(below)) = (prev, line_at)
                && below > above + 1
            {
                lines.push(Diff::seam());
            }
            prev = line_at;
            let num = line_at.filter(|&number| {
                let fresh = shown != Some(number);
                if fresh {
                    shown = Some(number);
                }
                fresh
            });
            lines.push(Diff {
                sign,
                at: num,
                text: text.to_string(),
            });
        }
    }
    lay(lines, 0, &Spans::default(), true)
}

// One diff as rows: every line numbered at one width, the paired ones carrying the run they changed.
fn lay(lines: Vec<Diff>, floor: usize, spans: &Spans, fallback: bool) -> Vec<Row> {
    let width = lines
        .iter()
        .filter_map(|line| line.at)
        .map(|at| at.to_string().len())
        .max()
        .unwrap_or(0)
        .max(floor);
    let gone: Vec<usize> = (0..lines.len())
        .filter(|at| lines[*at].sign == Sign::Gone)
        .collect();
    let came: Vec<usize> = (0..lines.len())
        .filter(|at| lines[*at].sign == Sign::Came)
        .collect();
    let runs: Vec<Option<(Range<usize>, Range<usize>)>> = if gone.len() == came.len() {
        gone.iter()
            .zip(&came)
            .map(|(one, other)| pair_runs(&lines[*one].text, &lines[*other].text))
            .collect()
    } else {
        Vec::new()
    };
    let mut out: Vec<Row> = Vec::with_capacity(lines.len());
    let (mut left, mut right) = (0usize, 0usize);
    for line in lines {
        match line.sign {
            Sign::Same if line.text == "…" && line.at.is_none() => out.push(seam()),
            Sign::Same => out.push(context_row(line.at.unwrap_or(0), &line.text, width, spans)),
            Sign::Gone => {
                let span = runs.get(left).cloned().flatten().map(|(gone, _)| gone);
                left += 1;
                out.push(diff_row('-', line.at, &line.text, span, width));
            }
            Sign::Came => {
                let span = runs.get(right).cloned().flatten().map(|(_, came)| came);
                right += 1;
                out.push(diff_row('+', line.at, &line.text, span, width));
            }
        }
    }
    if fallback && out.is_empty() {
        out.push(Row::text(
            Lead::None,
            "(no changes)",
            Some(Ink::Fixed(fixed::DIFF_CONTEXT)),
        ));
    }
    out
}

fn seam() -> Row {
    Row::text(Lead::None, "…", Some(Ink::Fixed(fixed::DIFF_CONTEXT)))
}
