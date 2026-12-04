// Project the structure and the blocks into tree rows.

use std::collections::BTreeMap;

use super::layout::{self, ForkRef, NodeRef};
use super::rows::Row;
use super::zone::Node;
use crate::ui::tui::zone::Structure;

// Rows in tree order. `only_user` keeps user messages.
pub fn rows(structure: &Structure, blocks: &BTreeMap<i64, Node>, only_user: bool) -> Vec<Row> {
    // Every shaped block id, and whether it opens its round; a block the window did not carry still gets a row, only without a summary.
    let mut held: BTreeMap<i64, (bool, Option<&Node>)> = BTreeMap::new();
    for turn in structure.turns() {
        let first = turn.ranges.first().map(|[lo, _]| *lo);
        for [lo, hi] in &turn.ranges {
            for id in *lo..=*hi {
                held.entry(id).or_insert((Some(id) == first, None));
            }
        }
    }
    for (id, node) in blocks {
        let first = held.get(id).map(|(first, _)| *first).unwrap_or(false);
        held.insert(*id, (first, Some(node)));
    }

    let selected: Vec<(i64, Row)> = held
        .into_iter()
        .filter(|(_, (first, node))| {
            !only_user || *first || node.is_some_and(|node| node.kind == "user")
        })
        .map(|(id, (first, node))| {
            let row = match node {
                Some(node) => Row {
                    geom: Default::default(),
                    block_id: id,
                    text: node.text.clone(),
                    body: node.body.clone(),
                    fork: 0,
                    kind: node.kind.clone(),
                },
                None => Row {
                    geom: Default::default(),
                    block_id: id,
                    text: format!("block: #{id}"),
                    body: None,
                    fork: 0,
                    kind: if first {
                        "user".to_string()
                    } else {
                        "block".to_string()
                    },
                },
            };
            (id, row)
        })
        .collect();

    let refs: Vec<NodeRef> = selected
        .iter()
        .map(|(id, _)| NodeRef {
            block: *id,
            session: 0,
        })
        .collect();
    let forks = [ForkRef {
        id: 0,
        parent: None,
        fork_block: None,
    }];
    let placed = layout::rows(&forks, &refs);
    placed
        .into_iter()
        .filter_map(|p| {
            let mut row = selected.get(p.src)?.1.clone();
            row.geom = p.geom;
            Some(row)
        })
        .collect()
}
