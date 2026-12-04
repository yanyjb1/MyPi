// The session tree's geometry: how deep a row indents, which sibling it links to, where the trunk lines fall.
// Copied from pi's `tree-selector`, as the reader asked. Three rules: a single child stays level with its parent,
// only a fork indents, and siblings are told apart by `├─` / `└─` with an ancestor's fork dropping a `│`.
// Each level is `COL_STEP` columns. Pure functions; no state.

use std::collections::HashMap;

// Columns one level takes: `├` `─` and a blank.
pub const COL_STEP: usize = 3;

// One node in the time-ordered flat list (one row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeRef {
    // `block_id`.
    pub block: i64,
    // The session it belongs to.
    pub session: i64,
}

// Where a fork hangs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForkRef {
    pub id: i64,
    pub parent: Option<i64>,
    pub fork_block: Option<i64>,
}

// One row's geometry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RowGeom {
    // How many levels this row indents.
    pub indent: usize,
    // The connector: `Some(true)` = last sibling (`└─`), `Some(false)` = more follow (`├─`), `None` = none drawn.
    pub connector: Option<bool>,
    // Levels that take a trunk line: (level, drawn or not). Undrawn still takes its column, which is what keeps the text aligned.
    pub gutters: Vec<(usize, bool)>,
}

impl RowGeom {
    // How many columns the prefix takes.
    pub fn prefix_cols(&self) -> usize {
        self.indent * COL_STEP
    }

    // Whether level `level` draws a trunk line; `None` = that level draws nothing and stays blank.
    pub fn gutter(&self, level: usize) -> Option<bool> {
        self.gutters
            .iter()
            .find(|(l, _)| *l == level)
            .map(|(_, show)| *show)
    }

    // Which level the connector lands on: always the one below this row's indent, level with its parent.
    pub fn connector_level(&self) -> Option<usize> {
        self.connector.map(|_| self.indent.saturating_sub(1))
    }
}

// One row on the tree: which node of the flat list, and its geometry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub src: usize,
    pub geom: RowGeom,
}

// The flat list comes in time order, not as a tree. Here the previous block in a session is the next one's parent,
// and a fork's first block hangs on the block its `fork_block` names. A parent always precedes its child, so one
// pass is enough. The way back out is preorder, so a branch's content follows where it forked.
pub fn rows(forks: &[ForkRef], nodes: &[NodeRef]) -> Vec<Placed> {
    let n = nodes.len();
    let fork_of: HashMap<i64, Option<i64>> = forks.iter().map(|f| (f.id, f.fork_block)).collect();

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut roots: Vec<usize> = Vec::new();
    // The index of every block's last row: a fork and a session's next block both hang on it.
    let mut block_last: HashMap<i64, usize> = HashMap::new();
    let mut session_prev_block: HashMap<i64, i64> = HashMap::new();

    for (i, node) in nodes.iter().enumerate() {
        let parent = if let Some(&prev_row) = block_last.get(&node.block) {
            // The same block's next entry, the two halves of one tool exchange.
            Some(prev_row)
        } else if let Some(&prev_block) = session_prev_block.get(&node.session) {
            // The previous block in the same session.
            block_last.get(&prev_block).copied()
        } else {
            // The session's first block hangs on the parent session's fork, which may sit in an ancestor prefix or in the parent's own blocks; `block_last` answers both.
            fork_of
                .get(&node.session)
                .copied()
                .flatten()
                .and_then(|fb| block_last.get(&fb).copied())
        };
        match parent {
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
        block_last.insert(node.block, i);
        session_prev_block.insert(node.session, node.block);
    }

    let mut out: Vec<Placed> = Vec::with_capacity(n);
    let mut stack: Vec<(usize, usize, Option<bool>, Vec<(usize, bool)>)> = Vec::new();
    for &r in roots.iter().rev() {
        stack.push((r, 0, None, Vec::new()));
    }
    while let Some((idx, indent, connector, gutters)) = stack.pop() {
        let kids = &children[idx];
        let multi = kids.len() > 1;
        // Only a fork indents; a single chain stays flush left.
        let child_indent = if multi { indent + 1 } else { indent };
        // This row carries a connector, so its branch drops a line at that level; only a non-last sibling draws it, since the last one has nothing to its left.
        let child_gutters = match connector {
            Some(is_last) => {
                let mut g = gutters.clone();
                g.push((indent.saturating_sub(1), !is_last));
                g
            }
            // A single chain adds no line: the child inherits as it stands.
            None => gutters.clone(),
        };
        out.push(Placed {
            src: idx,
            geom: RowGeom {
                indent,
                connector,
                gutters,
            },
        });
        for (k, &child) in kids.iter().enumerate().rev() {
            let is_last = k + 1 == kids.len();
            stack.push((
                child,
                child_indent,
                if multi { Some(is_last) } else { None },
                child_gutters.clone(),
            ));
        }
    }
    out
}
