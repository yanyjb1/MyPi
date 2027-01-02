// The Makefile sorter: each rule target and each `define ... endef` block forms one piece.

use std::path::Path;

use super::LANGUAGE;
use super::parse::{is_assignment, is_directive, target_name};
use crate::server::agent::tools::fs::lang::{Line, Table};

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Table::new(lines.len(), &LANGUAGE);

    let mut open_define: Option<(usize, Option<String>)> = None;
    let mut open_target: Option<(usize, usize, String)> = None;
    let mut continued = false;

    for (i, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim();
        let ends_cont = raw.trim_end_matches('\r').ends_with('\\');

        if let Some((start, name)) = open_define.clone() {
            if trimmed == "endef" {
                out.span(start, i, Some("define".to_string()), name);
                open_define = None;
            }
            continued = ends_cont;
            continue;
        }

        if continued {
            if let Some((_, ref mut last, _)) = open_target {
                *last = i;
            }
            continued = ends_cont;
            continue;
        }

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continued = false;
            continue;
        }

        if raw.starts_with('\t') {
            if let Some((_, ref mut last, _)) = open_target {
                *last = i;
            }
            continued = ends_cont;
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("define ")
            .or_else(|| trimmed.strip_prefix("define\t"))
        {
            flush_target(&mut out, &mut open_target);
            let name = rest.split_whitespace().next().map(str::to_string);
            open_define = Some((i, name));
            continued = false;
            continue;
        }

        if is_directive(trimmed) {
            continued = ends_cont;
            continue;
        }

        if !is_assignment(raw)
            && let Some(name) = target_name(raw)
        {
            flush_target(&mut out, &mut open_target);
            open_target = Some((i, i, name));
            continued = ends_cont;
            continue;
        }

        flush_target(&mut out, &mut open_target);
        continued = ends_cont;
    }

    flush_target(&mut out, &mut open_target);
    out
}

fn flush_target(out: &mut Table, open: &mut Option<(usize, usize, String)>) {
    if let Some((start, end, name)) = open.take() {
        out.span(start, end, Some("target".to_string()), Some(name));
    }
}

// The kind of piece this line opens: `target` or `define`.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}
