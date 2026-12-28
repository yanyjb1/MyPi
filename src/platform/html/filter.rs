// Global noise lists and pure-Rust DOM filtering shared by `browser` and `fetch`.

use super::dom::Dom;
use super::selector::parse_selector;

// The whole subtrees and class tokens no page is read for, whatever site it came from: the scan removes them before any site rule runs, so the prose and the controls it answers are both already free of them.
pub(crate) const DROP: [&str; 12] = [
    "script", "style", "noscript", "template", "svg", "canvas", "iframe", "object", "embed", "nav",
    "footer", "aside",
];

pub(crate) const CHROME: [&str; 14] = [
    "nav",
    "navbar",
    "menu",
    "sidebar",
    "breadcrumb",
    "footer",
    "cookie",
    "advert",
    "ads",
    "share",
    "social",
    "subscribe",
    "newsletter",
    "related",
];

// One kept region from a site rule: what to keep, what to ignore inside it, and what to flatten to plain text.
pub(crate) struct Region<'a> {
    pub selector: &'a str,
    pub drops: &'a [String],
    pub plaintify: &'a [String],
}

// Per-node filter decisions computed once over a `Dom`.
pub(crate) struct FilterMask {
    roots: Vec<usize>,
    ignored: Vec<bool>,
    plain: Vec<bool>,
}

impl FilterMask {
    pub(crate) fn apply(dom: &Dom, regions: &[Region<'_>]) -> Self {
        let mut ignored = vec![false; dom.len()];
        let mut plain = vec![false; dom.len()];
        let body = dom.find(dom.root(), "body").unwrap_or_else(|| dom.root());

        let mut roots: Vec<(usize, &[String], &[String])> = Vec::new();
        for region in regions {
            let Some(sel) = parse_selector(region.selector) else {
                continue;
            };
            if let Some(hit) = sel.find_first(dom, dom.root()) {
                roots.push((hit, region.drops, region.plaintify));
            }
        }
        if roots.is_empty() {
            roots.push((body, &[], &[]));
        }

        let mut kept_roots = Vec::with_capacity(roots.len());
        for (root, drops, plaintify) in roots {
            kept_roots.push(root);
            mark_global_noise(dom, root, true, &mut ignored);
            for raw in drops {
                if let Some(sel) = parse_selector(raw) {
                    let mut hits = Vec::new();
                    sel.find_all(dom, root, &mut hits);
                    for hit in hits {
                        if hit < ignored.len() {
                            ignored[hit] = true;
                        }
                    }
                }
            }
            for raw in plaintify {
                if let Some(sel) = parse_selector(raw) {
                    let mut hits = Vec::new();
                    sel.find_all(dom, root, &mut hits);
                    for hit in hits {
                        if hit < plain.len() {
                            plain[hit] = true;
                        }
                    }
                }
            }
        }

        Self {
            roots: kept_roots,
            ignored,
            plain,
        }
    }

    pub(crate) fn roots(&self) -> &[usize] {
        &self.roots
    }

    pub(crate) fn is_ignored(&self, node: usize) -> bool {
        self.ignored.get(node).copied().unwrap_or(false)
    }

    pub(crate) fn is_plain(&self, node: usize) -> bool {
        self.plain.get(node).copied().unwrap_or(false)
    }
}

fn mark_global_noise(dom: &Dom, node: usize, is_root: bool, ignored: &mut [bool]) {
    if !is_root && is_noise(dom, node) {
        if node < ignored.len() {
            ignored[node] = true;
        }
        return;
    }
    for &child in dom.children(node) {
        mark_global_noise(dom, child, false, ignored);
    }
}

fn is_noise(dom: &Dom, node: usize) -> bool {
    let Some(name) = dom.name(node) else {
        return false;
    };
    if DROP.contains(&name) {
        return true;
    }
    if dom.attr(node, "hidden").is_some()
        || dom
            .attr(node, "aria-hidden")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    {
        return true;
    }
    dom.attr(node, "class")
        .unwrap_or_default()
        .split_whitespace()
        .any(|token| CHROME.iter().any(|c| token.eq_ignore_ascii_case(c)))
}
