// Project the structure and the blocks into tree rows.

use std::collections::BTreeMap;

use super::layout::{self, ForkRef, NodeRef, RowGeom};
use super::zone::Node;
use crate::ui::tui::zone::Structure;

// One line of the tree. A block is a line.
#[derive(Debug, Clone)]
pub struct Row {
    pub geom: RowGeom,
    pub block_id: i64,
    // Display text: `user: the first few words…`.
    pub text: String,
    // The block's own text when it is a user message.
    pub body: Option<String>,
    // Role class for colouring.
    pub kind: String,
}

// Rows in tree order. `only_user` keeps user messages.
pub fn rows(structure: &Structure, blocks: &BTreeMap<i64, Node>, only_user: bool) -> Vec<Row> {
    // Every shaped block id, and whether it opens its round; a block the window did not carry still gets a row, only without a summary.
    let mut held: BTreeMap<i64, (bool, Option<&Node>)> = BTreeMap::new();
    for turn in structure.turns() {
        let first = turn.ranges.first().map(|[lo, _]| *lo);
        for id in turn.blocks() {
            held.entry(id).or_insert((Some(id) == first, None));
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
                    kind: node.kind.clone(),
                },
                None => Row {
                    geom: Default::default(),
                    block_id: id,
                    text: format!("block: #{id}"),
                    body: None,
                    kind: if first { "user" } else { "block" }.to_string(),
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
    layout::rows(&forks, &refs)
        .into_iter()
        .filter_map(|p| {
            let mut row = selected.get(p.src)?.1.clone();
            row.geom = p.geom;
            Some(row)
        })
        .collect()
}
