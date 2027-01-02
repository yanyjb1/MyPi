// The Diff / Patch sorter: each file header and each `@@ ... @@` hunk forms one piece.

use std::path::Path;

use super::LANGUAGE;
use crate::server::agent::tools::fs::lang::{Line, Table};

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Table::new(lines.len(), &LANGUAGE);
    let mut files: Vec<(usize, Option<String>)> = Vec::new();
    let mut hunks: Vec<(usize, Option<String>)> = Vec::new();

    for (idx, raw) in lines.iter().enumerate() {
        if let Some(rest) = raw.strip_prefix("diff --git ") {
            let name = rest
                .split_whitespace()
                .last()
                .map(|s| s.strip_prefix("b/").unwrap_or(s).to_string());
            files.push((idx, name));
        } else if raw.starts_with("--- ")
            && lines.get(idx + 1).is_some_and(|next| next.starts_with("+++ "))
            && files.last().is_none_or(|(start, _)| idx.saturating_sub(*start) > 4)
        {
            let name = lines[idx + 1]
                .strip_prefix("+++ ")
                .and_then(|s| s.split_whitespace().next())
                .map(|s| s.strip_prefix("b/").unwrap_or(s).to_string());
            files.push((idx, name));
        } else if raw.starts_with("@@ ") {
            let header = raw
                .find(" @@")
                .map(|end| raw[..end + 3].to_string())
                .unwrap_or_else(|| raw.to_string());
            hunks.push((idx, Some(header)));
        }
    }

    for (i, (start, name)) in files.iter().enumerate() {
        let end = files
            .get(i + 1)
            .map(|(next, _)| next.saturating_sub(1))
            .unwrap_or_else(|| lines.len().saturating_sub(1));
        out.reach(*start, end, Some("file".to_string()), name.clone());
    }

    for (i, (start, header)) in hunks.iter().enumerate() {
        let next_hunk = hunks.get(i + 1).map(|(n, _)| *n);
        let next_file = files
            .iter()
            .find(|(f, _)| *f > *start)
            .map(|(f, _)| *f);
        let limit = match (next_hunk, next_file) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => lines.len(),
        };
        let end = limit.saturating_sub(1);
        out.reach(*start, end, Some("hunk".to_string()), header.clone());
    }

    out
}

// The kind of piece this line opens: `file` or `hunk`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}
