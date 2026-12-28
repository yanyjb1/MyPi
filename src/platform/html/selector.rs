// Lightweight pure-Rust CSS selector parser and matcher over `Dom`, covering the subset used by `web-rules.json`.

use super::dom::Dom;

#[derive(Debug)]
pub(crate) struct SelectorList(Vec<Selector>);

#[derive(Debug)]
struct Selector {
    // Alternating sequence of compound selectors separated by combinators, left to right.
    first: Compound,
    rest: Vec<(Combinator, Compound)>,
}

#[derive(Debug, Clone, Copy)]
enum Combinator {
    Descendant,
    Child,
    NextSibling,
    SubsequentSibling,
}

#[derive(Debug, Default)]
struct Compound {
    parts: Vec<Simple>,
}

#[derive(Debug)]
enum Simple {
    Any,
    Tag(String),
    Id(String),
    Class(String),
    Attr {
        name: String,
        op: Option<AttrOp>,
        value: String,
    },
    Has {
        direct_child: bool,
        inner: SelectorList,
    },
    Not(SelectorList),
    FirstChild,
    LastChild,
    NthChild(usize),
    NthOfType(usize),
}

#[derive(Debug, Clone, Copy)]
enum AttrOp {
    Exact,
    Prefix,
    Suffix,
    Contains,
    Word,
}

pub(crate) fn parse_selector(raw: &str) -> Option<SelectorList> {
    let items = split_top_level(raw, b',');
    let mut list = Vec::new();
    for item in items {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        list.push(parse_one(trimmed)?);
    }
    (!list.is_empty()).then_some(SelectorList(list))
}

impl SelectorList {
    pub(crate) fn matches(&self, dom: &Dom, node: usize, scope: Option<usize>) -> bool {
        if dom.name(node).is_none() {
            return false;
        }
        self.0.iter().any(|sel| sel.matches(dom, node, scope))
    }

    pub(crate) fn find_first(&self, dom: &Dom, root: usize) -> Option<usize> {
        find_first_rec(dom, root, root, self)
    }

    pub(crate) fn find_all(&self, dom: &Dom, root: usize, out: &mut Vec<usize>) {
        find_all_rec(dom, root, root, self, out);
    }
}

fn find_first_rec(dom: &Dom, node: usize, scope: usize, sel: &SelectorList) -> Option<usize> {
    for &child in dom.children(node) {
        if sel.matches(dom, child, Some(scope)) {
            return Some(child);
        }
        if let Some(found) = find_first_rec(dom, child, scope, sel) {
            return Some(found);
        }
    }
    None
}

fn find_all_rec(
    dom: &Dom,
    node: usize,
    scope: usize,
    sel: &SelectorList,
    out: &mut Vec<usize>,
) {
    for &child in dom.children(node) {
        if sel.matches(dom, child, Some(scope)) {
            out.push(child);
        }
        find_all_rec(dom, child, scope, sel, out);
    }
}

impl Selector {
    fn matches(&self, dom: &Dom, node: usize, scope: Option<usize>) -> bool {
        self.match_at(dom, node, self.rest.len(), scope)
    }

    fn match_at(&self, dom: &Dom, node: usize, index: usize, scope: Option<usize>) -> bool {
        let compound = if index == 0 {
            &self.first
        } else {
            &self.rest[index - 1].1
        };
        if !compound.matches(dom, node, scope) {
            return false;
        }
        if index == 0 {
            return true;
        }
        let combinator = self.rest[index - 1].0;
        match combinator {
            Combinator::Child => {
                let Some(parent) = dom.parent(node) else {
                    return false;
                };
                if scope.is_some_and(|s| parent == s) {
                    return false;
                }
                self.match_at(dom, parent, index - 1, scope)
            }
            Combinator::Descendant => {
                let mut cur = dom.parent(node);
                while let Some(ancestor) = cur {
                    if scope.is_some_and(|s| ancestor == s) {
                        break;
                    }
                    if self.match_at(dom, ancestor, index - 1, scope) {
                        return true;
                    }
                    cur = dom.parent(ancestor);
                }
                false
            }
            Combinator::NextSibling => {
                let Some(prev) = dom.prev_element_sibling(node) else {
                    return false;
                };
                self.match_at(dom, prev, index - 1, scope)
            }
            Combinator::SubsequentSibling => {
                let mut cur = dom.prev_element_sibling(node);
                while let Some(prev) = cur {
                    if self.match_at(dom, prev, index - 1, scope) {
                        return true;
                    }
                    cur = dom.prev_element_sibling(prev);
                }
                false
            }
        }
    }
}

impl Compound {
    fn matches(&self, dom: &Dom, node: usize, scope: Option<usize>) -> bool {
        if self.parts.is_empty() {
            return false;
        }
        self.parts
            .iter()
            .all(|part| part.matches(dom, node, scope))
    }
}

impl Simple {
    fn matches(&self, dom: &Dom, node: usize, scope: Option<usize>) -> bool {
        match self {
            Simple::Any => dom.name(node).is_some(),
            Simple::Tag(name) => dom.name(node) == Some(name.as_str()),
            Simple::Id(id) => dom.attr(node, "id") == Some(id.as_str()),
            Simple::Class(cls) => dom.has_class(node, cls),
            Simple::Attr { name, op, value } => {
                let Some(actual) = dom.attr(node, name) else {
                    return false;
                };
                match op {
                    None => true,
                    Some(AttrOp::Exact) => actual == value,
                    Some(AttrOp::Prefix) => !value.is_empty() && actual.starts_with(value.as_str()),
                    Some(AttrOp::Suffix) => !value.is_empty() && actual.ends_with(value.as_str()),
                    Some(AttrOp::Contains) => !value.is_empty() && actual.contains(value.as_str()),
                    Some(AttrOp::Word) => actual.split_whitespace().any(|w| w == value),
                }
            }
            Simple::Has {
                direct_child,
                inner,
            } => {
                if *direct_child {
                    dom.children(node)
                        .iter()
                        .any(|&child| inner.matches(dom, child, Some(node)))
                } else {
                    inner.find_first(dom, node).is_some()
                }
            }
            Simple::Not(inner) => !inner.matches(dom, node, scope),
            Simple::FirstChild => dom
                .element_siblings(node)
                .first()
                .is_some_and(|&first| first == node),
            Simple::LastChild => dom
                .element_siblings(node)
                .last()
                .is_some_and(|&last| last == node),
            Simple::NthChild(n) => {
                *n > 0
                    && dom
                        .element_siblings(node)
                        .get(n - 1)
                        .is_some_and(|&at| at == node)
            }
            Simple::NthOfType(n) => {
                if *n == 0 {
                    return false;
                }
                let Some(tag) = dom.name(node) else {
                    return false;
                };
                dom.element_siblings(node)
                    .into_iter()
                    .filter(|&sib| dom.name(sib) == Some(tag))
                    .nth(n - 1)
                    .is_some_and(|at| at == node)
            }
        }
    }
}

fn split_top_level(input: &str, sep: u8) -> Vec<&str> {
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut paren = 0usize;
    let mut bracket = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            x if x == sep && paren == 0 && bracket == 0 => {
                out.push(&input[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&input[start..]);
    out
}

fn parse_one(input: &str) -> Option<Selector> {
    let bytes = input.as_bytes();
    let mut at = 0;
    skip_ws(bytes, &mut at);
    let first = parse_compound(input, &mut at)?;
    let mut rest = Vec::new();
    while at < bytes.len() {
        let had_ws = skip_ws(bytes, &mut at);
        if at >= bytes.len() {
            break;
        }
        let comb = match bytes[at] {
            b'>' => {
                at += 1;
                skip_ws(bytes, &mut at);
                Combinator::Child
            }
            b'+' => {
                at += 1;
                skip_ws(bytes, &mut at);
                Combinator::NextSibling
            }
            b'~' => {
                at += 1;
                skip_ws(bytes, &mut at);
                Combinator::SubsequentSibling
            }
            _ if had_ws => Combinator::Descendant,
            _ => return None,
        };
        let next = parse_compound(input, &mut at)?;
        rest.push((comb, next));
    }
    Some(Selector { first, rest })
}

fn parse_compound(input: &str, at: &mut usize) -> Option<Compound> {
    let bytes = input.as_bytes();
    let mut compound = Compound::default();
    while *at < bytes.len() {
        match bytes[*at] {
            b' ' | b'\t' | b'\n' | b'\r' | b'>' | b'+' | b'~' => break,
            b'*' => {
                *at += 1;
                compound.parts.push(Simple::Any);
            }
            b'#' => {
                *at += 1;
                let ident = read_ident(input, at);
                if ident.is_empty() {
                    return None;
                }
                compound.parts.push(Simple::Id(ident));
            }
            b'.' => {
                *at += 1;
                let ident = read_ident(input, at);
                if ident.is_empty() {
                    return None;
                }
                compound.parts.push(Simple::Class(ident));
            }
            b'[' => {
                compound.parts.push(parse_attr(input, at)?);
            }
            b':' => {
                compound.parts.push(parse_pseudo(input, at)?);
            }
            _ => {
                let ident = read_ident(input, at);
                if ident.is_empty() {
                    return None;
                }
                compound.parts.push(Simple::Tag(ident.to_ascii_lowercase()));
            }
        }
    }
    (!compound.parts.is_empty()).then_some(compound)
}

fn parse_attr(input: &str, at: &mut usize) -> Option<Simple> {
    let bytes = input.as_bytes();
    if bytes.get(*at) != Some(&b'[') {
        return None;
    }
    *at += 1;
    skip_ws(bytes, at);
    let name = read_ident(input, at).to_ascii_lowercase();
    if name.is_empty() {
        return None;
    }
    skip_ws(bytes, at);
    if bytes.get(*at) == Some(&b']') {
        *at += 1;
        return Some(Simple::Attr {
            name,
            op: None,
            value: String::new(),
        });
    }
    let op = match bytes.get(*at) {
        Some(b'=') => {
            *at += 1;
            AttrOp::Exact
        }
        Some(b'^') if bytes.get(*at + 1) == Some(&b'=') => {
            *at += 2;
            AttrOp::Prefix
        }
        Some(b'$') if bytes.get(*at + 1) == Some(&b'=') => {
            *at += 2;
            AttrOp::Suffix
        }
        Some(b'*') if bytes.get(*at + 1) == Some(&b'=') => {
            *at += 2;
            AttrOp::Contains
        }
        Some(b'~') if bytes.get(*at + 1) == Some(&b'=') => {
            *at += 2;
            AttrOp::Word
        }
        _ => return None,
    };
    skip_ws(bytes, at);
    let value = if matches!(bytes.get(*at), Some(b'"' | b'\'')) {
        let quote = bytes[*at];
        *at += 1;
        let mut out = String::new();
        while *at < bytes.len() && bytes[*at] != quote {
            if bytes[*at] == b'\\' && *at + 1 < bytes.len() {
                *at += 1;
            }
            out.push(bytes[*at] as char);
            *at += 1;
        }
        if bytes.get(*at) != Some(&quote) {
            return None;
        }
        *at += 1;
        out
    } else {
        let start = *at;
        while *at < bytes.len() && !bytes[*at].is_ascii_whitespace() && bytes[*at] != b']' {
            *at += 1;
        }
        input[start..*at].to_string()
    };
    skip_ws(bytes, at);
    if bytes.get(*at) != Some(&b']') {
        return None;
    }
    *at += 1;
    Some(Simple::Attr {
        name,
        op: Some(op),
        value,
    })
}

fn parse_pseudo(input: &str, at: &mut usize) -> Option<Simple> {
    let bytes = input.as_bytes();
    if bytes.get(*at) != Some(&b':') {
        return None;
    }
    *at += 1;
    if bytes.get(*at) == Some(&b':') {
        return None;
    }
    let name = read_ident(input, at).to_ascii_lowercase();
    if name.is_empty() {
        return None;
    }
    if bytes.get(*at) == Some(&b'(') {
        let inner = read_balanced_parens(input, at)?;
        match name.as_str() {
            "has" => {
                let trimmed = inner.trim();
                let (direct_child, rest) = match trimmed.strip_prefix('>') {
                    Some(after) => (true, after.trim()),
                    None => (false, trimmed),
                };
                Some(Simple::Has {
                    direct_child,
                    inner: parse_selector(rest)?,
                })
            }
            "not" => Some(Simple::Not(parse_selector(inner.trim())?)),
            "nth-child" => Some(Simple::NthChild(inner.trim().parse::<usize>().ok()?)),
            "nth-of-type" => Some(Simple::NthOfType(inner.trim().parse::<usize>().ok()?)),
            _ => None,
        }
    } else {
        match name.as_str() {
            "first-child" => Some(Simple::FirstChild),
            "last-child" => Some(Simple::LastChild),
            _ => None,
        }
    }
}

fn read_balanced_parens<'a>(input: &'a str, at: &mut usize) -> Option<&'a str> {
    let bytes = input.as_bytes();
    if bytes.get(*at) != Some(&b'(') {
        return None;
    }
    *at += 1;
    let start = *at;
    let mut depth = 1usize;
    let mut quote: Option<u8> = None;
    while *at < bytes.len() {
        let b = bytes[*at];
        if let Some(q) = quote {
            if b == b'\\' {
                *at += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            *at += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    let slice = &input[start..*at];
                    *at += 1;
                    return Some(slice);
                }
            }
            _ => {}
        }
        *at += 1;
    }
    None
}

fn read_ident(input: &str, at: &mut usize) -> String {
    let bytes = input.as_bytes();
    let mut out = String::new();
    while *at < bytes.len() {
        let b = bytes[*at];
        if b == b'\\' && *at + 1 < bytes.len() {
            *at += 1;
            out.push(bytes[*at] as char);
            *at += 1;
            continue;
        }
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') || b >= 0x80 {
            let ch = input[*at..].chars().next().expect("valid utf8");
            out.push(ch);
            *at += ch.len_utf8();
            continue;
        }
        break;
    }
    out
}

fn skip_ws(bytes: &[u8], at: &mut usize) -> bool {
    let start = *at;
    while *at < bytes.len() && bytes[*at].is_ascii_whitespace() {
        *at += 1;
    }
    *at > start
}
