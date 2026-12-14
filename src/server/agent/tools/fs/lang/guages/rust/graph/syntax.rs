// Rust syntax helpers for the module graph: `mod` declarations, `pub` exports, and unified `use` statement scanning.

use std::path::Path;

use super::super::outline;
use crate::server::agent::tools::fs::lang::{self, Table};

// One parsed `use` statement from a Rust source file.
pub(super) struct UseStmt {
    // 0-based starting line.
    pub(super) line: usize,
    // Full statement prefix + body before `;` (e.g. `pub use a::b`).
    pub(super) raw: String,
    // Tree body after `use ` and before `;` (e.g. `a::b`).
    pub(super) body: String,
    pub(super) public: bool,
}

fn code_of(text: &str) -> outline::Code {
    outline::strip(text, outline::token)
}

// Does this text declare an external module (`mod x;`)?
pub(super) fn declares_modules(text: &str) -> bool {
    let code = code_of(text);
    let (lines, _) = code.lines();
    lines.into_iter().any(|line| {
        let line = strip_vis(strip_attrs(line.trim_start()));
        line.strip_prefix("mod ").is_some_and(|rest| {
            let rest = rest.trim_end();
            rest.ends_with(';') && !rest.contains('{')
        })
    })
}

// `pub mod x;` lines: 0-based line, module name, and visibility text.
pub(super) fn declarations(text: &str) -> Vec<(usize, (String, String))> {
    let mut out = Vec::new();
    let code = code_of(text);
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate() {
        let raw = strip_attrs(line.trim_start());
        let vis = if raw.starts_with("pub") {
            let rest = strip_vis(raw);
            if rest.len() < raw.len() {
                let end = raw
                    .find(')')
                    .map_or_else(|| raw.find(' ').unwrap_or(raw.len()), |i| i + 1);
                raw[..end].trim().to_string()
            } else {
                "pub".to_string()
            }
        } else {
            "private".to_string()
        };
        let Some(rest) = strip_vis(raw).strip_prefix("mod ") else {
            continue;
        };
        let rest = rest.trim_end();
        if !rest.ends_with(';') || rest.contains('{') {
            continue;
        }
        let name = rest.trim_end_matches(';').trim();
        if !name.is_empty() && !name.contains(' ') {
            out.push((at, (name.to_string(), vis)));
        }
    }
    out
}

// A file's `pub` items, signature only.
pub(super) fn export_items(path: &Path, text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let table = lang::table(path, text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let raw = strip_attrs(lines[i].trim_start());
        if !raw.starts_with("pub") || !exportable(&table, i) {
            i += 1;
            continue;
        }
        let mut buf = raw.to_string();
        let mut j = i;
        while !buf.contains('{') && !buf.contains(';') && j + 1 < lines.len() && j - i < 6 {
            j += 1;
            buf.push(' ');
            buf.push_str(lines[j].trim());
        }
        let cut = buf.find(['{', ';']).unwrap_or(buf.len());
        let signature = buf[..cut]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("( ", "(")
            .replace(" )", ")")
            .replace(",)", ")");
        out.push(signature);
        i = j + 1;
    }
    out
}

fn exportable(table: &Table, at: usize) -> bool {
    table.line(at).is_some_and(|line| {
        line.head()
            && !matches!(
                lang::shape(table, line),
                None | Some("use" | "impl" | "mod")
            )
    })
}

// Unified scanner for every `use` statement (both private and `pub use`), collapsing multi-line trees.
pub(super) fn scan_uses(text: &str) -> Vec<UseStmt> {
    let code = code_of(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let raw = strip_attrs(code.at(i).trim_start());
        let public = raw.starts_with("pub");
        let Some(rest) = strip_vis(raw).strip_prefix("use ") else {
            i += 1;
            continue;
        };
        let start = i;
        let mut raw_buf = if public {
            raw.to_string()
        } else {
            String::new()
        };
        let mut body_buf = rest.trim().to_string();
        while !body_buf.contains(';') && i + 1 < code.len() {
            i += 1;
            let next = code.at(i).trim();
            if public {
                raw_buf.push_str(next);
            }
            body_buf.push(' ');
            body_buf.push_str(next);
        }
        out.push(UseStmt {
            line: start,
            raw: if public {
                raw_buf.split(';').next().unwrap_or("").trim().to_string()
            } else {
                String::new()
            },
            body: body_buf.split(';').next().unwrap_or("").trim().to_string(),
            public,
        });
        i += 1;
    }
    out
}

// The `pub use` statements as single-line strings.
pub(super) fn re_exports(text: &str) -> Vec<String> {
    scan_uses(text)
        .into_iter()
        .filter(|stmt| stmt.public)
        .map(|stmt| stmt.raw)
        .collect()
}

// Expand a `use` tree into `(path_segments, bound_name)` pairs.
pub(super) fn expand_named(tree: &str) -> Vec<(Vec<String>, String)> {
    let tree = tree.trim();
    if tree.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(Vec<String>, String)> = Vec::new();
    if let Some((head, inner)) = split_group(tree) {
        for part in split_top(inner) {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some((nested, body)) = split_group(part) {
                let mut prefix = segments(head);
                prefix.extend(segments(nested));
                out.extend(expand_named(&format!("{}::{{{body}}}", prefix.join("::"))));
            } else {
                let mut prefix = segments(head);
                let (tail, name) = split_alias(part);
                prefix.extend(segments(tail));
                if named(&name) {
                    out.push((prefix, name));
                }
            }
        }
    } else {
        let (tail, name) = split_alias(tree);
        if named(&name) {
            out.push((segments(tail), name));
        }
    }
    out
}

fn named(name: &str) -> bool {
    !name.is_empty() && name != "*"
}

fn split_alias(text: &str) -> (&str, String) {
    let text = text.trim();
    if let Some((left, right)) = text.split_once(" as ") {
        (left.trim(), right.trim().to_string())
    } else {
        let name = text
            .rsplit("::")
            .find(|part| !part.is_empty())
            .unwrap_or("");
        (text, name.to_string())
    }
}

fn segments(text: &str) -> Vec<String> {
    let name = text.split(" as ").next().unwrap_or(text).trim();
    name.split("::")
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn split_group(tree: &str) -> Option<(&str, &str)> {
    let open = tree.find('{')?;
    let mut depth = 0;
    let mut close = None;
    for (at, ch) in tree.char_indices().skip(open) {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let head = tree[..open].trim_end_matches("::").trim();
    Some((head, &tree[open + 1..close]))
}

fn split_top(inner: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (at, ch) in inner.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&inner[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(&inner[start..]);
    out
}

// Drop leading `pub` / `pub(...)` visibility prefix.
pub(crate) fn strip_vis(line: &str) -> &str {
    let line = line.trim_start();
    let Some(rest) = line.strip_prefix("pub") else {
        return line;
    };
    let rest = rest.trim_start();
    if let Some(inner) = rest.strip_prefix('(')
        && let Some(end) = inner.find(')')
    {
        return inner[end + 1..].trim_start();
    }
    rest
}

// Drop consecutive leading `#[...]` / `#![...]` attributes.
pub(crate) fn strip_attrs(mut line: &str) -> &str {
    loop {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("#[") && !trimmed.starts_with("#![") {
            return trimmed;
        }
        match attrs_end(trimmed) {
            Some(end) => line = &trimmed[end..],
            None => return trimmed,
        }
    }
}

fn attrs_end(line: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (at, ch) in line.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
            _ => {}
        }
    }
    None
}
