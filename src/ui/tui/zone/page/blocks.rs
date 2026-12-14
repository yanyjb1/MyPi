// Grouping the block ids a page wants into the contiguous ranges the server answers one at a time.

use std::collections::HashSet;

use crate::ui::tui::zone::Structure;

// The structural range one block sits in, as the conversation's turns name it.
fn span_of(structure: &Structure, id: i64) -> Option<(i64, i64)> {
    structure
        .turns()
        .flat_map(|round| round.ranges.iter())
        .find(|[lo, hi]| *lo <= id && id <= *hi)
        .map(|[lo, hi]| (*lo, *hi))
}

// The missing ids as contiguous ranges that never cross one structural range, each asked for once and only once.
pub fn merge_ranges(
    ids: &[i64],
    structure: &Structure,
    asking: &mut HashSet<[i64; 2]>,
) -> Vec<[i64; 2]> {
    let mut ranges: Vec<[i64; 2]> = Vec::new();
    for &id in ids {
        let Some((start, _)) = span_of(structure, id) else {
            continue;
        };
        match ranges.last_mut() {
            Some(last) if last[1] + 1 == id && last[0] >= start => last[1] = id,
            _ => ranges.push([id, id]),
        }
    }
    ranges
        .into_iter()
        .filter(|range| asking.insert(*range))
        .collect()
}
