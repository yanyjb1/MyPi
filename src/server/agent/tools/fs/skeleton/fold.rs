// Folded source projections: splice diff sides (+/- with middle folding) and fault seams (context around a range).

use super::mask;

// How many lines one side of a diff shows before its middle is folded away.
const SIDE: usize = 12;

// One side of a diff, numbered by where its lines stand in the file, folding the middle past `SIDE`.
pub(crate) fn diff_side(lines: &[String], first: usize, sign: char, width: usize) -> Vec<String> {
    let rows: Vec<(usize, &str)> = lines
        .iter()
        .enumerate()
        .map(|(at, line)| (first + at, line.as_str()))
        .collect();
    let draw = |at: usize, text: &str| format!("{sign} {at:>width$}|{}", mask::line(text));
    if rows.len() <= SIDE {
        return rows.iter().map(|(at, text)| draw(*at, text)).collect();
    }
    let half = SIDE / 2;
    let mut out: Vec<String> = rows[..half]
        .iter()
        .map(|(at, text)| draw(*at, text))
        .collect();
    out.push(format!("  [+{} lines]", rows.len() - SIDE));
    out.extend(
        rows[rows.len() - half..]
            .iter()
            .map(|(at, text)| draw(*at, text)),
    );
    out
}

// The lines around one 1-based range: two above, its own edges, two below, the middle folded when the range is long.
pub(crate) fn seam(raw: &[&str], first: usize, last: usize, width: usize) -> Vec<String> {
    let n = raw.len();
    if n == 0 {
        return Vec::new();
    }
    let first = first.clamp(1, n);
    let last = last.clamp(1, n).max(first);
    let mut picks: Vec<Option<usize>> = Vec::new();

    for at in first.saturating_sub(2).max(1)..first {
        picks.push(Some(at));
    }
    let inside: Vec<usize> = (first..=last).collect();
    let long = inside.len() > 8;
    for at in inside.iter().take(if long { 3 } else { inside.len() }) {
        picks.push(Some(*at));
    }
    if long {
        picks.push(None);
        for at in &inside[inside.len() - 3..] {
            picks.push(Some(*at));
        }
    }
    for at in last + 1..=(last + 2).min(n) {
        picks.push(Some(at));
    }
    picks
        .into_iter()
        .map(|at| match at {
            Some(at) => format!("{:>width$} | {}", at, raw[at - 1], width = width),
            None => "…".to_string(),
        })
        .collect()
}
