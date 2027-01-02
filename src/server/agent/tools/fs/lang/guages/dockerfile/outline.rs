// The Dockerfile sorter: each `FROM` build stage and each multi-line instruction forms one piece.

use std::path::Path;

use super::LANGUAGE;
use super::parse::{detect_escape, heredoc_markers, strip_continuation};
use crate::server::agent::tools::fs::lang::{Line, Table};

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Table::new(lines.len(), &LANGUAGE);
    let esc = detect_escape(&lines);

    let mut stages: Vec<(usize, Option<String>)> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        let start = i;
        let first_word = trimmed.split_whitespace().next().unwrap_or("");
        let upper = first_word.to_ascii_uppercase();
        if upper == "FROM" {
            stages.push((start, stage_name(trimmed)));
        }

        let mut end = start;
        let mut heredocs: Vec<(String, bool)> = heredoc_markers(trimmed);
        let mut cont = strip_continuation(lines[end], esc).is_some();
        while cont && end + 1 < lines.len() {
            end += 1;
            let next_trim = lines[end].trim();
            if next_trim.starts_with('#') {
                continue;
            }
            heredocs.extend(heredoc_markers(next_trim));
            cont = strip_continuation(lines[end], esc).is_some();
        }
        for (marker, strip_tabs) in heredocs {
            while end + 1 < lines.len() {
                end += 1;
                let candidate = if strip_tabs {
                    lines[end].trim_start_matches('\t')
                } else {
                    lines[end]
                };
                if candidate.trim_end() == marker {
                    break;
                }
            }
        }
        if end > start && upper != "FROM" {
            out.span(start, end, Some("instruction".to_string()), Some(upper));
        }
        i = end + 1;
    }

    for (idx, (start, name)) in stages.iter().enumerate() {
        let limit = stages
            .get(idx + 1)
            .map(|(next, _)| *next)
            .unwrap_or(lines.len());
        let mut close = *start;
        for row in (*start..limit).rev() {
            let t = lines[row].trim();
            if !t.is_empty() && !t.starts_with('#') {
                close = row;
                break;
            }
        }
        out.span(*start, close, Some("stage".to_string()), name.clone());
    }
    out
}

// The kind of piece this line opens: `stage` or `instruction`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

fn stage_name(line: &str) -> Option<String> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    for (idx, tok) in tokens.iter().enumerate().skip(1) {
        if tok.eq_ignore_ascii_case("AS")
            && let Some(alias) = tokens.get(idx + 1)
        {
            return Some((*alias).to_string());
        }
    }
    tokens
        .iter()
        .skip(1)
        .find(|t| !t.starts_with("--"))
        .map(|s| (*s).to_string())
}
