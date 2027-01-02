// The PHP 8+ relations: `A::b` / `A.b` for class/interface/trait/enum members, and lone symbol x-ray declarations.

use std::path::Path;

use super::outline::strip_modifiers;
use crate::server::agent::tools::fs::lang::graph::{Loader, view};
use crate::server::agent::tools::fs::lang::{
    self, Line, Relation, Row, Source, SymbolIndex, Table,
};

// How PHP's relations read: `Class::member` or `Class.member`.
pub(crate) const RELATIONS: SymbolIndex = SymbolIndex { scan };

const MEMBERS: usize = 12;

fn scan(sources: &[Source], root: &Path, query: &str, _loader: &Loader) -> Relation {
    let mut used = Vec::new();
    if let Some((a, b)) = two_segments(query) {
        let mut rows = Vec::new();
        let members = type_rows(sources, root, &a, &b, &mut used);
        if members.is_empty() {
            rows.push(Row {
                heading: None,
                text: format!("[type] {a}::{b}: no type `{a}` declares `{b}`"),
            });
        } else {
            rows.push(Row {
                heading: Some(format!("[type] {a}::{b}")),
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

fn type_rows(
    sources: &[Source],
    root: &Path,
    a: &str,
    b: &str,
    used: &mut Vec<usize>,
) -> Vec<Row> {
    let mut rows = Vec::new();
    let prop_target = format!("${b}");
    for (at, src) in sources.iter().enumerate() {
        let raw: Vec<&str> = src.text.lines().collect();
        let label = view::rel(root, src.path);
        let mut mine: Vec<String> = Vec::new();

        for (index, line) in src.table.pieces() {
            if !matches!(
                lang::shape(src.table, line),
                Some("class" | "interface" | "trait" | "enum")
            ) || declared_name(src.table, line).as_deref() != Some(a)
            {
                continue;
            }
            let end = src.table.end(index).unwrap_or(index);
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
            // Match class properties (`public string $b;` or `case b;`).
            for (row_idx, text) in raw.iter().enumerate().take(end).skip(index + 1) {
                let t = text.trim();
                let is_prop = t.contains(&prop_target)
                    && (t.starts_with("public ")
                        || t.starts_with("protected ")
                        || t.starts_with("private ")
                        || t.starts_with("readonly ")
                        || t.starts_with("var "));
                let is_case = t
                    .strip_prefix("case ")
                    .and_then(|r| r.strip_prefix(b))
                    .is_some_and(|r| r.is_empty() || r.starts_with(|c: char| !c.is_alphanumeric() && c != '_'));
                if is_prop || is_case {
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
    if !matches!(
        kind,
        "class" | "interface" | "trait" | "enum" | "fn" | "const"
    ) {
        return None;
    }
    let s = strip_modifiers(line.exact.as_deref()?.trim());
    let after = [
        "class ",
        "interface ",
        "trait ",
        "enum ",
        "function ",
        "const ",
    ]
    .iter()
    .find_map(|kw| s.strip_prefix(*kw))?
    .trim_start()
    .trim_start_matches('&')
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
    let (a, b) = query
        .split_once("::")
        .or_else(|| query.split_once('.'))?;
    if b.contains("::") || b.contains('.') {
        return None;
    }
    let b = b.trim_start_matches('$');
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
