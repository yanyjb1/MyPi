// The session tree's geometry: how deep a row indents, which sibling it links to, and where the trunk lines fall.

// Columns one level takes: connector, dash, and a blank.
pub const COL_STEP: usize = 3;

// One row's geometry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RowGeom {
    // How many levels this row indents.
    pub indent: usize,
    // The connector: Some(true) = last sibling, Some(false) = more follow, None = none drawn.
    pub connector: Option<bool>,
    // Levels that take a trunk line: (level, drawn or not).
    pub gutters: Vec<(usize, bool)>,
}

impl RowGeom {
    // How many columns the prefix takes.
    pub fn prefix_cols(&self) -> usize {
        self.indent * COL_STEP
    }

    // Whether level `level` draws a trunk line; None = that level draws nothing and stays blank.
    pub fn gutter(&self, level: usize) -> Option<bool> {
        self.gutters
            .iter()
            .find(|(l, _)| *l == level)
            .map(|(_, show)| *show)
    }

    // Which level the connector lands on: always the one below this row's indent.
    pub fn connector_level(&self) -> Option<usize> {
        self.connector.map(|_| self.indent.saturating_sub(1))
    }
}

// One row on the tree: which node index, and its geometry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub src: usize,
    pub geom: RowGeom,
}

// Preorder layout over an already-assembled forest: a single chain stays flush, only forks indent.
pub fn place_tree(roots: &[usize], children: &[Vec<usize>]) -> Vec<Placed> {
    let mut out: Vec<Placed> = Vec::with_capacity(children.len());
    let mut stack: Vec<(usize, usize, Option<bool>, Vec<(usize, bool)>)> = Vec::new();
    let multi_roots = roots.len() > 1;
    for (k, &r) in roots.iter().enumerate().rev() {
        let is_last = k + 1 == roots.len();
        stack.push((
            r,
            usize::from(multi_roots),
            multi_roots.then_some(is_last),
            Vec::new(),
        ));
    }
    while let Some((idx, indent, connector, gutters)) = stack.pop() {
        let kids = &children[idx];
        let multi = kids.len() > 1;
        let child_indent = if multi { indent + 1 } else { indent };
        let child_gutters = match connector {
            Some(is_last) => {
                let mut g = gutters.clone();
                g.push((indent.saturating_sub(1), !is_last));
                g
            }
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
