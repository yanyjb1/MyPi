// Rust relations: `A::b` as a type member or module member, and a bare name's x-ray declarations and impls.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::graph::{strip_attrs, strip_vis};
use crate::server::agent::tools::fs::item;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::{
    self, Line, Relation, Row, Source, SymbolIndex, Table,
};

pub(crate) const RELATIONS: SymbolIndex = SymbolIndex { scan };

const MEMBERS: usize = 12;
const IMPLS: usize = 8;

fn scan(sources: &[Source], root: &Path, query: &str, loader: &Loader) -> Relation {
    let mut used = Vec::new();
    if let Some((a, b)) = two_segments(query) {
        let mut rows = Vec::new();
        let mine = type_rows(sources, root, &a, &b, MEMBERS, &mut used);
        if mine.is_empty() {
            rows.push(plain(format!(
                "[type] {a}::{b}: no `{a}` in this crate declares `{b}`; this is not a \
                 crate-defined type member"
            )));
        } else {
            rows.push(heading(format!("[type] {a}::{b}")));
            rows.extend(mine);
        }
        rows.push(plain(String::new()));
        let (module, known) = module_rows(sources, root, &a, &b, &mut used, loader);
        if module.is_empty() {
            let text = if known {
                format!("[module] {a}::{b}: module `{a}` declares no `{b}`")
            } else {
                format!("[module] {a}::{b}: no module `{a}` in this crate")
            };
            rows.push(plain(text));
        } else {
            rows.push(heading(format!("[module] {a}::{b}")));
            rows.extend(module);
        }
        return Relation { rows, used };
    }
    if let Some(name) = single_name(query) {
        let rows = x_ray_rows(sources, root, name, MEMBERS, IMPLS, &mut used);
        if !rows.is_empty() {
            return Relation { rows, used };
        }
    }
    Relation {
        rows: Vec::new(),
        used: Vec::new(),
    }
}

fn type_rows(
    sources: &[Source],
    root: &Path,
    a: &str,
    b: &str,
    cap: usize,
    used: &mut Vec<usize>,
) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for (at, src) in sources.iter().enumerate() {
        let raw: Vec<&str> = src.text.lines().collect();
        let label = view::rel(root, src.path);
        for (index, piece) in src.table.pieces() {
            let shape = lang::shape(src.table, piece);
            if !matches!(shape, Some("impl" | "trait" | "struct" | "enum" | "union"))
                || !binds(src.table, piece, a)
            {
                continue;
            }
            let mut mine: Vec<String> = Vec::new();
            if matches!(shape, Some("impl" | "trait")) {
                for (member_at, member) in src.table.inner(index) {
                    if binds(src.table, member, b)
                        && matches!(
                            lang::shape(src.table, member),
                            Some("fn" | "const" | "type" | "static")
                        )
                    {
                        mine.push(member_row(src.table, member_at));
                    }
                }
            }
            if matches!(shape, Some("enum" | "struct")) {
                let end = src.table.end(index).unwrap_or(index);
                for line in members(&raw, index + 1, end, b) {
                    mine.push(format!("{}  {}", line + 1, raw[line]));
                }
            }
            if mine.is_empty() {
                continue;
            }
            used.push(at);
            rows.push(plain(format!("  {label}:{}  {}", index + 1, exact(piece))));
            push_capped(&mut rows, &mine, cap);
        }
    }
    rows
}

fn module_rows(
    sources: &[Source],
    root: &Path,
    a: &str,
    b: &str,
    used: &mut Vec<usize>,
    loader: &Loader,
) -> (Vec<Row>, bool) {
    let mut rows: Vec<Row> = Vec::new();
    let mut known = false;
    let mut seen: BTreeSet<(String, usize)> = BTreeSet::new();
    for (at, src) in sources.iter().enumerate() {
        let Some(base) = src.path.parent() else {
            continue;
        };
        for (index, declaration) in src.table.pieces() {
            if lang::shape(src.table, declaration) != Some("mod")
                || !binds(src.table, declaration, a)
            {
                continue;
            }
            let end = src.table.end(index).unwrap_or(index);
            let inline = end > index;
            let mut roots: Vec<PathBuf> = Vec::new();
            if !inline {
                let mut search = base.to_path_buf();
                let stem = src
                    .path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                if !matches!(stem, "mod" | "lib" | "main" | "") {
                    let beside = base.join(stem);
                    if loader.is_dir(&beside) {
                        search = beside;
                    }
                }
                let dir = search.join(a);
                let single = search.join(format!("{a}.rs"));
                if loader.is_dir(&dir) {
                    roots.push(dir);
                }
                if loader.is_file(&single) {
                    roots.push(single);
                }
                if roots.is_empty() {
                    continue;
                }
            }
            known = true;
            for (other, target) in sources.iter().enumerate() {
                let inside = roots
                    .iter()
                    .any(|root| target.path == *root || target.path.starts_with(root));
                if !inside && (!inline || other != at) {
                    continue;
                }
                let label = view::rel(root, target.path);
                for (item_at, piece) in target.table.pieces() {
                    if !binds(target.table, piece, b)
                        || lang::shape(target.table, piece) == Some("use")
                    {
                        continue;
                    }
                    if other == at && inline && !(item_at > index && item_at <= end) {
                        continue;
                    }
                    if !seen.insert((label.clone(), item_at)) {
                        continue;
                    }
                    let one = item::Item::from_line(item_at, piece);
                    used.push(other);
                    rows.push(plain(format!(
                        "  {label}:{}  {}  ({}..{})",
                        one.first(),
                        one.exact_str(),
                        one.first(),
                        one.last()
                    )));
                }
            }
        }
    }
    (rows, known)
}

fn x_ray_rows(
    sources: &[Source],
    root: &Path,
    name: &str,
    cap: usize,
    impls: usize,
    used: &mut Vec<usize>,
) -> Vec<Row> {
    let declares = |src: &Source, line: &Line| {
        matches!(
            lang::shape(src.table, line),
            Some("struct" | "enum" | "trait" | "union")
        ) && binds(src.table, line, name)
    };
    if !sources.iter().any(|src| {
        src.table
            .pieces()
            .iter()
            .any(|(_, line)| declares(src, line))
    }) {
        return Vec::new();
    }
    let mut rows: Vec<Row> = vec![heading(format!("[x-ray] {name}"))];
    for (at, src) in sources.iter().enumerate() {
        let label = view::rel(root, src.path);
        for (index, line) in src.table.pieces() {
            if !declares(src, line) {
                continue;
            }
            let one = item::Item::from_line(index, line);
            used.push(at);
            rows.push(plain(format!(
                "  {label}:{}  {}  ({}..{})",
                one.first(),
                one.exact_str(),
                one.first(),
                one.last()
            )));
        }
    }
    let mut blocks = 0usize;
    let mut listed = 0usize;
    for (at, src) in sources.iter().enumerate() {
        let label = view::rel(root, src.path);
        for (index, line) in src.table.pieces() {
            if lang::shape(src.table, line) != Some("impl") || !binds(src.table, line, name) {
                continue;
            }
            blocks += 1;
            if listed >= impls {
                continue;
            }
            listed += 1;
            let one = item::Item::from_line(index, line);
            used.push(at);
            rows.push(plain(format!(
                "  {label}:{}..{}  {}",
                one.first(),
                one.last(),
                one.exact_str()
            )));
            let mine: Vec<String> = src
                .table
                .inner(index)
                .into_iter()
                .map(|(member_at, _)| member_row(src.table, member_at))
                .collect();
            push_capped(&mut rows, &mine, cap);
        }
    }
    if blocks == 0 {
        rows.push(plain("  [no impl blocks in this crate]".to_string()));
    } else if blocks > listed {
        rows.push(plain(format!("  [+{} more impl blocks]", blocks - listed)));
    }
    rows
}

fn plain(text: String) -> Row {
    Row {
        heading: None,
        text,
    }
}

fn heading(text: String) -> Row {
    Row {
        heading: Some(text),
        text: String::new(),
    }
}

fn push_capped(rows: &mut Vec<Row>, items: &[String], cap: usize) {
    for row in items.iter().take(cap) {
        rows.push(plain(format!("    {row}")));
    }
    if items.len() > cap {
        rows.push(plain(format!("    [+{} more]", items.len() - cap)));
    }
}

fn exact(line: &Line) -> &str {
    line.exact.as_deref().unwrap_or("")
}

fn member_row(table: &Table, at: usize) -> String {
    let end = table.end(at).unwrap_or(at);
    format!(
        "{}..{}  {}",
        at + 1,
        end + 1,
        table.line(at).map_or("", exact)
    )
}

fn members(raw: &[&str], from: usize, to: usize, name: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for (at, text) in raw.iter().enumerate().take(to.min(raw.len())).skip(from) {
        let line = strip_vis(strip_attrs(text));
        let Some(rest) = line.strip_prefix(name) else {
            continue;
        };
        if matches!(
            rest.chars().next(),
            None | Some(' ' | ',' | '{' | '(' | '=' | ':' | ';' | '<')
        ) {
            out.push(at);
        }
    }
    out
}

fn binds(table: &Table, line: &Line, word: &str) -> bool {
    let (Some(kind), Some(exact)) = (lang::shape(table, line), line.exact.as_deref()) else {
        return false;
    };
    match kind {
        "use" | "extern" | "macro" => false,
        "impl" => {
            let (target, trait_name) = impl_names(exact);
            target.as_deref() == Some(word) || trait_name.as_deref() == Some(word)
        }
        _ => after_word(exact, kind).and_then(bare_name).as_deref() == Some(word),
    }
}

fn impl_names(header: &str) -> (Option<String>, Option<String>) {
    match header.rfind(" for ") {
        Some(at) => (type_name(&header[at + 5..]), own_target(&header[..at])),
        None => (own_target(header), None),
    }
}

fn after_word<'a>(header: &'a str, word: &str) -> Option<&'a str> {
    let bytes = header.as_bytes();
    let mut from = 0;
    while let Some(rel) = header[from..].find(word) {
        let start = from + rel;
        let end = start + word.len();
        let before_ok = start == 0
            || !bytes[start - 1].is_ascii_alphanumeric() && bytes[start - 1] != b'_';
        let after_ok = end == bytes.len()
            || !bytes[end].is_ascii_alphanumeric() && bytes[end] != b'_';
        if before_ok && after_ok {
            return Some(&header[end..]);
        }
        from = end;
    }
    None
}

fn own_target(header: &str) -> Option<String> {
    type_name(after_word(header, "impl")?)
}

fn type_name(text: &str) -> Option<String> {
    let mut rest = text.trim();
    loop {
        let trimmed = rest.trim_start();
        if let Some(next) = trimmed.strip_prefix('&').or_else(|| trimmed.strip_prefix('!')) {
            rest = next;
            continue;
        }
        if let Some(next) = trimmed.strip_prefix('<') {
            rest = skip_angle(next)?;
            continue;
        }
        if let Some(next) = trimmed
            .strip_prefix("mut ")
            .or_else(|| trimmed.strip_prefix("dyn "))
            .or_else(|| trimmed.strip_prefix("for "))
        {
            rest = next;
            continue;
        }
        if let Some(after) = trimmed.strip_prefix('\'') {
            let len = after
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            rest = &after[len..];
            continue;
        }
        rest = trimmed;
        break;
    }
    let head = rest
        .split(['<', '(', '[', '+', ' ', '\n'])
        .next()
        .unwrap_or("")
        .trim();
    let segment = head.rsplit("::").next().unwrap_or("").trim();
    match segment.chars().next() {
        Some(c) if c.is_alphabetic() || c == '_' => Some(segment.to_string()),
        _ => None,
    }
}

fn skip_angle(text: &str) -> Option<&str> {
    let mut depth = 1i64;
    let mut prev = '\0';
    for (at, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => {
                if !matches!(prev, '-' | '=') {
                    depth -= 1;
                }
                if depth == 0 {
                    return Some(&text[at + 1..]);
                }
            }
            _ => {}
        }
        prev = c;
    }
    None
}

fn bare_name(tail: &str) -> Option<String> {
    let word: String = tail
        .trim_start()
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!word.is_empty()).then_some(word)
}

fn two_segments(query: &str) -> Option<(String, String)> {
    let (a, b) = query.trim().split_once("::")?;
    (!b.contains("::") && ident(a) && ident(b)).then(|| (a.to_string(), b.to_string()))
}

fn single_name(query: &str) -> Option<&str> {
    let query = query.trim();
    ident(query).then_some(query)
}

fn ident(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}
