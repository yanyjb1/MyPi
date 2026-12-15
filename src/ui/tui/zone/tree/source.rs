// Project flat session branches and cached blocks into deduplicated tree rows on the client side.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use super::layout::{self, RowGeom};
use super::zone::Node;
use crate::ui::tui::zone::Structure;

// One branch received in `call/init` as a flat linear structure.
#[derive(Debug, Clone)]
pub struct Branch {
    pub id: i64,
    pub parent: Option<i64>,
    pub structure: Structure,
}

// One line of the tree: one deduplicated block positioned in the branch forest.
#[derive(Debug, Clone)]
pub struct Row {
    pub geom: RowGeom,
    pub block_id: i64,
    pub session_id: i64,
    pub turn_id: i64,
    pub current: bool,
    // Display text: `user: the first few words…`.
    pub text: String,
    // The block's own text when it is a user message.
    pub body: Option<String>,
    // Role class for colouring.
    pub kind: String,
}

struct Entry {
    block_id: i64,
    session_id: i64,
    turn_id: i64,
    first: bool,
    current: bool,
}

// Assemble a deduplicated forest from flat branches and lay it out in preorder.
pub fn rows(
    branches: &[Branch],
    current_session: Option<i64>,
    blocks: &BTreeMap<i64, Node>,
    only_user: bool,
) -> Vec<Row> {
    let ordered = topo_order(branches);
    let mut entries: Vec<Entry> = Vec::new();
    let mut children: Vec<Vec<usize>> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut seen_block: HashMap<i64, usize> = HashMap::new();

    for branch in ordered {
        let is_current = current_session == Some(branch.id);
        let mut prev: Option<usize> = None;
        for turn in branch.structure.turns().rev() {
            let first_block = turn.ranges.first().map(|[lo, _]| *lo);
            for block_id in turn.blocks() {
                if let Some(&existing) = seen_block.get(&block_id) {
                    if is_current {
                        entries[existing].current = true;
                        entries[existing].session_id = branch.id;
                        entries[existing].turn_id = turn.id;
                    }
                    prev = Some(existing);
                    continue;
                }
                let idx = entries.len();
                entries.push(Entry {
                    block_id,
                    session_id: branch.id,
                    turn_id: turn.id,
                    first: Some(block_id) == first_block,
                    current: is_current,
                });
                children.push(Vec::new());
                match prev {
                    Some(p) => children[p].push(idx),
                    None => roots.push(idx),
                }
                seen_block.insert(block_id, idx);
                prev = Some(idx);
            }
        }
    }

    let mut tool_calls: HashSet<&str> = HashSet::new();
    let mut tool_outcomes: HashMap<&str, bool> = HashMap::new();
    for node in blocks.values() {
        let Some(cid) = node.call_id.as_deref() else {
            continue;
        };
        if node.kind == "tool_call" {
            tool_calls.insert(cid);
        } else if node.kind == "tool_result"
            && let Some(ok) = node.ok
        {
            tool_outcomes.insert(cid, ok);
        }
    }

    let (roots, children) = if only_user {
        let keep: Vec<bool> = entries
            .iter()
            .map(|e| {
                e.first
                    || blocks
                        .get(&e.block_id)
                        .is_some_and(|node| node.kind == "user")
            })
            .collect();
        compress_tree(&roots, &children, &keep)
    } else if !tool_calls.is_empty() {
        let keep: Vec<bool> = entries
            .iter()
            .map(|e| {
                !blocks.get(&e.block_id).is_some_and(|node| {
                    node.kind == "tool_result"
                        && node
                            .call_id
                            .as_deref()
                            .is_some_and(|cid| tool_calls.contains(cid))
                })
            })
            .collect();
        compress_tree(&roots, &children, &keep)
    } else {
        (roots, children)
    };

    layout::place_tree(&roots, &children)
        .into_iter()
        .filter_map(|p| {
            let entry = entries.get(p.src)?;
            let row = match blocks.get(&entry.block_id) {
                Some(node) => Row {
                    geom: p.geom,
                    block_id: entry.block_id,
                    session_id: entry.session_id,
                    turn_id: entry.turn_id,
                    current: entry.current,
                    text: format_node_text(node, &tool_outcomes),
                    body: node.body.clone(),
                    kind: node.kind.clone(),
                },
                None => Row {
                    geom: p.geom,
                    block_id: entry.block_id,
                    session_id: entry.session_id,
                    turn_id: entry.turn_id,
                    current: entry.current,
                    text: format!("block: #{}", entry.block_id),
                    body: None,
                    kind: if entry.first { "user" } else { "block" }.to_string(),
                },
            };
            Some(row)
        })
        .collect()
}

// Render one cached block's summary text; paired tool calls become `tool_call: <name> [intent] [ok|error]`.
fn format_node_text(node: &Node, tool_outcomes: &HashMap<&str, bool>) -> String {
    if node.kind != "tool_call" {
        return node.text.clone();
    }
    let name = node.tool_name.as_deref().unwrap_or("tool");
    let mut parts = vec![name];
    if let Some(intent) = node.intent.as_deref().filter(|s| !s.is_empty()) {
        parts.push(intent);
    }
    if let Some(ok) = node
        .call_id
        .as_deref()
        .and_then(|cid| tool_outcomes.get(cid).copied())
    {
        parts.push(if ok { "ok" } else { "error" });
    }
    format!("tool_call: {}", parts.join(" "))
}

// Collapse filtered-out nodes while keeping the remaining branch topology intact.
fn compress_tree(
    roots: &[usize],
    children: &[Vec<usize>],
    keep: &[bool],
) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut new_roots = Vec::new();
    let mut new_children: Vec<Vec<usize>> = vec![Vec::new(); children.len()];
    let mut stack: Vec<(usize, Option<usize>)> = Vec::new();
    for &r in roots.iter().rev() {
        stack.push((r, None));
    }
    while let Some((idx, anc)) = stack.pop() {
        let next_anc = if keep[idx] {
            match anc {
                Some(p) => new_children[p].push(idx),
                None => new_roots.push(idx),
            }
            Some(idx)
        } else {
            anc
        };
        for &child in children[idx].iter().rev() {
            stack.push((child, next_anc));
        }
    }
    (new_roots, new_children)
}

// Sort branches parent-before-child so shared prefixes are anchored on the earliest branch first.
fn topo_order(branches: &[Branch]) -> Vec<&Branch> {
    let ids: HashSet<i64> = branches.iter().map(|b| b.id).collect();
    let mut kids: BTreeMap<Option<i64>, Vec<&Branch>> = BTreeMap::new();
    for branch in branches {
        let key = branch.parent.filter(|p| ids.contains(p));
        kids.entry(key).or_default().push(branch);
    }
    for list in kids.values_mut() {
        list.sort_by_key(|b| b.id);
    }
    let mut out = Vec::with_capacity(branches.len());
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();
    if let Some(roots) = kids.get(&None) {
        for &b in roots {
            if seen.insert(b.id) {
                queue.push_back(b);
            }
        }
    }
    while let Some(b) = queue.pop_front() {
        out.push(b);
        if let Some(next) = kids.get(&Some(b.id)) {
            for &c in next {
                if seen.insert(c.id) {
                    queue.push_back(c);
                }
            }
        }
    }
    for branch in branches {
        if seen.insert(branch.id) {
            out.push(branch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_structure(turns: &[(i64, Vec<[i64; 2]>)]) -> Structure {
        let mut s = Structure::default();
        for (id, ranges) in turns {
            s.update(Some(*id), ranges, false);
        }
        s
    }

    #[test]
    fn deduplicates_shared_prefix_and_indents_fork() {
        let branches = vec![
            Branch {
                id: 1,
                parent: None,
                structure: make_structure(&[(1, vec![[1, 2]]), (2, vec![[3, 4]])]),
            },
            Branch {
                id: 2,
                parent: Some(1),
                structure: make_structure(&[(10, vec![[1, 2]]), (11, vec![[5, 6]])]),
            },
        ];
        let rows = rows(&branches, Some(2), &BTreeMap::new(), false);
        let ids: Vec<i64> = rows.iter().map(|r| r.block_id).collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5, 6]);
        // Shared prefix (1, 2) stays flush and is owned by current session 2.
        assert_eq!(rows[0].geom.indent, 0);
        assert_eq!(rows[1].geom.indent, 0);
        assert!(rows[0].current && rows[0].session_id == 2);
        // Fork children (3 and 5) indent by 1 with connectors.
        assert_eq!(rows[2].geom.indent, 1);
        assert_eq!(rows[2].geom.connector, Some(false));
        assert_eq!(rows[4].geom.indent, 1);
        assert_eq!(rows[4].geom.connector, Some(true));
    }

    #[test]
    fn supports_root_fork_with_no_shared_prefix() {
        let branches = vec![
            Branch {
                id: 1,
                parent: None,
                structure: make_structure(&[(1, vec![[1, 2]])]),
            },
            Branch {
                id: 2,
                parent: Some(1),
                structure: make_structure(&[(2, vec![[3, 4]])]),
            },
        ];
        let rows = rows(&branches, Some(1), &BTreeMap::new(), false);
        let ids: Vec<i64> = rows.iter().map(|r| r.block_id).collect();
        assert_eq!(ids, vec![1, 2, 3, 4]);
        assert_eq!(rows[0].geom.indent, 1);
        assert_eq!(rows[0].geom.connector, Some(false));
        assert_eq!(rows[2].geom.indent, 1);
        assert_eq!(rows[2].geom.connector, Some(true));
    }

    #[test]
    fn merges_paired_tool_call_and_result_into_one_row() {
        let branches = vec![Branch {
            id: 1,
            parent: None,
            structure: make_structure(&[(1, vec![[1, 4]])]),
        }];
        let mut blocks = BTreeMap::new();
        blocks.insert(
            1,
            Node {
                kind: "user".to_string(),
                text: "user: hi".to_string(),
                body: Some("hi".to_string()),
                call_id: None,
                tool_name: None,
                intent: None,
                ok: None,
            },
        );
        blocks.insert(
            2,
            Node {
                kind: "tool_call".to_string(),
                text: "tool_call: shell".to_string(),
                body: None,
                call_id: Some("c1".to_string()),
                tool_name: Some("shell".to_string()),
                intent: Some("list files".to_string()),
                ok: None,
            },
        );
        blocks.insert(
            3,
            Node {
                kind: "tool_result".to_string(),
                text: "tool_result: ok".to_string(),
                body: None,
                call_id: Some("c1".to_string()),
                tool_name: None,
                intent: None,
                ok: Some(true),
            },
        );
        blocks.insert(
            4,
            Node {
                kind: "assistant".to_string(),
                text: "assistant: done".to_string(),
                body: None,
                call_id: None,
                tool_name: None,
                intent: None,
                ok: None,
            },
        );
        let rows = rows(&branches, Some(1), &blocks, false);
        let ids: Vec<i64> = rows.iter().map(|r| r.block_id).collect();
        assert_eq!(ids, vec![1, 2, 4]);
        assert_eq!(rows[1].text, "tool_call: shell list files ok");
    }
}
