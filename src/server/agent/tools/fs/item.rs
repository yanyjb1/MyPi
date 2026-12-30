// Unified zero-copy structural item model over `lang::Table`: borrowed spans, nesting hierarchy, and hit grouping.

use super::lang::{Line, Table};
use crate::server::agent::tools::summary;

// One structural block borrowed from `Table`: 0-based inclusive span, exact header slice, and envelope flag.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Item<'a> {
    pub(crate) open: usize,
    pub(crate) close: usize,
    pub(crate) exact: Option<&'a str>,
    pub(crate) enveloped: bool,
}

impl<'a> Item<'a> {
    pub(crate) fn from_line(open: usize, line: &'a Line) -> Self {
        let close = line.mate.unwrap_or(open);
        Self {
            open,
            close,
            exact: line.exact.as_deref(),
            enveloped: open < close || line.mate.is_some(),
        }
    }

    pub(crate) fn first(self) -> usize {
        self.open + 1
    }

    pub(crate) fn last(self) -> usize {
        self.close + 1
    }

    pub(crate) fn exact_str(self) -> &'a str {
        self.exact.unwrap_or("")
    }

    pub(crate) fn head(self) -> String {
        summary::flat(self.exact_str().trim())
    }

    pub(crate) fn contains(self, line: usize) -> bool {
        self.open <= line && line <= self.close
    }

    pub(crate) fn span(self) -> Span {
        Span {
            open: self.open,
            close: self.close,
            enveloped: self.enveloped,
        }
    }
}

// Owned lifetime-free span of one item, used when stored alongside an `Arc<Table>`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Span {
    pub(crate) open: usize,
    pub(crate) close: usize,
    pub(crate) enveloped: bool,
}

impl Span {
    pub(crate) fn lone(at: usize) -> Self {
        Self {
            open: at,
            close: at,
            enveloped: false,
        }
    }

    pub(crate) fn first(self) -> usize {
        self.open + 1
    }
}

// One item span together with the 0-based hit lines that landed inside it (ascending).
#[derive(Debug, Clone)]
pub(crate) struct HitItem {
    pub(crate) item: Span,
    pub(crate) hits: Vec<usize>,
}

// Lazy iterator over every named structural item in the file, in line order.
pub(crate) fn all(table: &Table) -> impl Iterator<Item = Item<'_>> {
    table
        .pieces()
        .into_iter()
        .map(|(open, line)| Item::from_line(open, line))
}

// The innermost item holding a 0-based line.
pub(crate) fn innermost(table: &Table, at: usize) -> Option<Item<'_>> {
    let (open, line) = table.innermost(at)?;
    Some(Item::from_line(open, line))
}

// The outermost item holding a 0-based line.
pub(crate) fn outermost(table: &Table, at: usize) -> Option<Item<'_>> {
    let (open, line) = table.around(at).into_iter().next()?;
    Some(Item::from_line(open, line))
}

// The item directly enclosing the item that opens on 0-based `open`.
pub(crate) fn outer(table: &Table, open: usize) -> Option<Item<'_>> {
    let chain = table.around(open);
    let spot = chain.iter().position(|(at, _)| *at == open)?;
    let (at, line) = chain.get(spot.checked_sub(1)?)?;
    Some(Item::from_line(*at, line))
}

// The innermost `max_depth` named items holding a 0-based line, outermost first, joined by ` > `.
pub(crate) fn breadcrumb(table: &Table, at: usize, max_depth: usize) -> Option<String> {
    let chain = table.around(at);
    let tail: Vec<&str> = chain
        .iter()
        .rev()
        .take(max_depth)
        .rev()
        .filter_map(|(_, line)| line.exact.as_deref())
        .collect();
    (!tail.is_empty()).then(|| tail.join(" > "))
}

// Ancestor items strictly enclosing the item at 0-based `open`, formatted as `<exact> (first..last)`.
pub(crate) fn ancestor_labels(table: &Table, open: usize) -> Vec<String> {
    table
        .around(open)
        .into_iter()
        .filter(|(at, _)| *at != open)
        .filter_map(|(at, line)| {
            let one = Item::from_line(at, line);
            let exact = one.exact?;
            Some(format!("{exact} ({}..{})", one.first(), one.last()))
        })
        .collect()
}

// Every named item matching `needle`: exact flattened `exact` matches first, falling back to boundary-aligned prefix matches.
pub(crate) fn find_by_header<'a>(table: &'a Table, needle: &str) -> Vec<Item<'a>> {
    let items: Vec<(Item<'a>, String)> = all(table)
        .filter_map(|one| Some((one, summary::flat(one.exact?))))
        .collect();
    let exact: Vec<Item<'a>> = items
        .iter()
        .filter(|(_, head)| head == needle)
        .map(|(one, _)| *one)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    items
        .into_iter()
        .filter(|(_, head)| header_prefix_match(head, needle))
        .map(|(one, _)| one)
        .collect()
}

fn header_prefix_match(head: &str, needle: &str) -> bool {
    let Some(rest) = head.strip_prefix(needle) else {
        return false;
    };
    let Some(next) = rest.chars().next() else {
        return true;
    };
    !is_word_char(next) || needle.chars().next_back().is_some_and(|c| !is_word_char(c))
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '-')
}

// Group ascending 0-based hit lines into non-overlapping enclosing items without cloning strings.
pub(crate) fn group_hits(table: &Table, hits: &[usize]) -> Vec<HitItem> {
    let mut out: Vec<HitItem> = Vec::new();
    for &line in hits {
        let found = innermost(table, line).map_or_else(|| Span::lone(line), Item::span);
        let mut held: Vec<usize> = Vec::new();
        while out
            .last()
            .is_some_and(|last| found.open <= last.item.open && found.close >= last.item.close)
        {
            let last = out.pop().expect("the guard just read it");
            held.extend(last.hits);
        }
        if held.is_empty()
            && let Some(cur) = out.last_mut()
            && found.open >= cur.item.open
            && found.close <= cur.item.close
        {
            cur.hits.push(line);
            continue;
        }
        held.push(line);
        held.sort_unstable();
        out.push(HitItem {
            item: found,
            hits: held,
        });
    }
    out
}
