// The Zig relations: `A.b` for container (`struct`/`enum`/`union`) or module members, and lone symbol x-ray declarations.

use std::path::Path;

use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::{
    self, Line, Relation, Row, Source, SymbolIndex, Table,
};

// How Zig's relations read: `Container.member` or `module.symbol`, named by a dot.
pub(crate) const RELATIONS: SymbolIndex = SymbolIndex { scan };

const MEMBERS: usize = 12;

fn scan(sources: &[Source], root: &Path, query: &str, _loader: &Loader) -> Relation {
    let mut used = Vec::new();
    if let Some((a, b)) = two_segments(query) {
        let mut rows = Vec::new();
        let members = container_rows(sources, root, &a, &b, &mut used);
        if members.is_empty() {
            rows.push(Row {
                heading: None,
                text: format!("[type] {a}.{b}: no type or module `{a}` declares `{b}`"),
            });
        } else {
            rows.push(Row {
                heading: Some(format!("[type] {a}.{b}")),
                text: String::new(),
            });
            rows.extend(members);
        }
        return Relation { rows, used };
    }
    if let Some(name) = single_name(query) {
        let rows = x_ray_rows(sources, root, name, &mut used);
        if rows.is_empty() {
            return Relation {
                rows: Vec::new(),
                used: Vec::new(),
            };
        }
        return Relation { rows, used };
    }
    Relation {
        rows: Vec::new(),
        used: Vec::new(),
    }
}

fn container_rows(
    sources: &[Source],
    root: &Path,
    a: &str,
    b: &str,
    used: &mut Vec<usize>,
) -> Vec<Row> {
    let mut rows = Vec::new();
    for (at, src) in sources.iter().enumerate() {
        let raw: Vec<&str> = src.text.lines().collect();
        let label = view::rel(root, src.path);
        let mut mine: Vec<String> = Vec::new();

        // Case 1: file stem matches `a` (since every `.zig` file is itself a struct/module).
        let file_matches = src
            .path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|stem| stem == a);
        if file_matches {
            for (index, line) in src.table.pieces() {
                if declared_name(src.table, line).as_deref() == Some(b) {
                    let end = src.table.end(index).unwrap_or(index);
                    mine.push(format!("{}..{}  {}", index + 1, end + 1, exact(line)));
                }
            }
        }

        // Case 2: named container `const A = struct/enum/union { ... }` in this file.
        for (index, line) in src.table.pieces() {
            if lang::shape(src.table, line) != Some("type")
                || declared_name(src.table, line).as_deref() != Some(a)
            {
                continue;
            }
            let end = src.table.end(index).unwrap_or(index);
            // Nested `fn`/`const`/`var` pieces inside `index..=end`.
            for (sub_idx, sub_line) in src.table.pieces() {
                if sub_idx > index
                    && sub_idx < end
                    && declared_name(src.table, sub_line).as_deref() == Some(b)
                {
                    let sub_end = src.table.end(sub_idx).unwrap_or(sub_idx);
                    mine.push(format!(
                        "{}..{}  {}",
                        sub_idx + 1,
                        sub_end + 1,
                        exact(sub_line)
                    ));
                }
            }
            // Struct/enum/union fields (`name: Type` or `name,`).
            for (row_idx, text) in raw.iter().enumerate().take(end).skip(index + 1) {
                let t = text.trim();
                if let Some(rest) = t.strip_prefix(b)
                    && rest
                        .trim_start()
                        .starts_with(|c: char| matches!(c, ':' | ',' | '='))
                {
                    let entry = format!("{}  {}", row_idx + 1, t);
                    if !mine.contains(&entry) {
                        mine.push(entry);
                    }
                }
            }
        }

        if mine.is_empty() {
            continue;
        }
        used.push(at);
        rows.push(Row {
            heading: None,
            text: format!("  {label}  {a}"),
        });
        for row in mine.iter().take(MEMBERS) {
            rows.push(Row {
                heading: None,
                text: format!("    {row}"),
            });
        }
        if mine.len() > MEMBERS {
            rows.push(Row {
                heading: None,
                text: format!("    [+{} more]", mine.len() - MEMBERS),
            });
        }
    }
    rows
}

fn x_ray_rows(sources: &[Source], root: &Path, name: &str, used: &mut Vec<usize>) -> Vec<Row> {
    let mut found = Vec::new();
    for (at, src) in sources.iter().enumerate() {
        let label = view::rel(root, src.path);
        for (index, line) in src.table.pieces() {
            if declared_name(src.table, line).as_deref() != Some(name) {
                continue;
            }
            used.push(at);
            found.push(Row {
                heading: None,
                text: format!(
                    "  {label}:{}  {}  ({}..{})",
                    index + 1,
                    exact(line),
                    index + 1,
                    src.table.end(index).unwrap_or(index) + 1
                ),
            });
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![Row {
        heading: Some(format!("[x-ray] {name}")),
        text: String::new(),
    }];
    rows.extend(found);
    rows
}

fn declared_name(table: &Table, line: &Line) -> Option<String> {
    let kind = lang::shape(table, line)?;
    if !matches!(kind, "fn" | "type" | "const" | "var") {
        return None;
    }
    let mut s = line.exact.as_deref()?.trim();
    loop {
        let next = s
            .strip_prefix("pub ")
            .or_else(|| s.strip_prefix("export "))
            .or_else(|| s.strip_prefix("extern "))
            .or_else(|| s.strip_prefix("inline "))
            .or_else(|| s.strip_prefix("noinline "))
            .or_else(|| s.strip_prefix("threadlocal "))
            .map(str::trim_start);
        match next {
            Some(rest) => s = rest,
            None => break,
        }
    }
    let after = s
        .strip_prefix("fn ")
        .or_else(|| s.strip_prefix("const "))
        .or_else(|| s.strip_prefix("var "))?
        .trim_start();
    let ident: String = after
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!ident.is_empty()).then_some(ident)
}

fn exact(line: &Line) -> &str {
    line.exact.as_deref().unwrap_or("")
}

fn two_segments(query: &str) -> Option<(String, String)> {
    let query = query.trim();
    let (a, b) = query.split_once('.')?;
    if b.contains('.') {
        return None;
    }
    (is_ident(a) && is_ident(b)).then(|| (a.to_string(), b.to_string()))
}

fn single_name(query: &str) -> Option<&str> {
    let query = query.trim();
    is_ident(query).then_some(query)
}

fn is_ident(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}
