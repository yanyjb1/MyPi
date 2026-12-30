// The workspace preparation a submit or a mailbox letter asks for, resolved from the session's directory.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::Value;

use crate::server::api::route::opt_bool_of;
use crate::server::api::{Api, Refuse};

const TERMS: [&str; 3] = ["AGENTS.md", "CLAUDE.md", "AI.md"];
const AI: &str = "AI.md";
const SECTIONS: [&str; 4] = [
    "[package]",
    "[workspace]",
    "[dependencies]",
    "[dev-dependencies]",
];

// The preparation text this ask expands to; `None` = neither the ask nor the config asked for it.
pub(crate) fn text(api: &Api, session: i64, ask: &Value) -> Result<Option<String>, Refuse> {
    if !wanted(api, session, ask)? {
        return Ok(None);
    }
    let cwd = super::skill::cwd(api, session)?;
    let words = ask
        .get("text")
        .and_then(Value::as_str)
        .is_some_and(|text| !text.trim().is_empty());
    Ok(payload(&cwd, words))
}

// Explicit `prepare: true`, or the config's switch on a session whose last landed round is a compaction or none.
fn wanted(api: &Api, session: i64, ask: &Value) -> Result<bool, Refuse> {
    if opt_bool_of(ask, "prepare")?.unwrap_or(false) {
        return Ok(true);
    }
    if !api
        .cfg()
        .get(crate::server::config::KEY_CONFIG_SERVER_AGENT_LOOP_AUTO_PREPARE)
    {
        return Ok(false);
    }
    let reader = api.reader()?;
    let list = reader.list(session)?;
    Ok(list
        .last()
        .is_none_or(|row| row["is_compaction"].as_bool() == Some(true)))
}

fn payload(cwd: &Path, words: bool) -> Option<String> {
    if cwd.as_os_str().is_empty() {
        return None;
    }
    let mut out = format!("cwd: {}\n", cwd.display());
    let picked = TERMS.iter().find_map(|&name| {
        std::fs::read_to_string(cwd.join(name))
            .ok()
            .map(|t| (name, t))
    });
    if let Some((name, text)) = &picked {
        section(&mut out, name, text);
    }
    if picked.as_ref().is_some_and(|(name, _)| *name == AI) {
        for (path, text) in related(cwd) {
            section(&mut out, &path, &text);
        }
    }
    if let Some(text) = manifest(cwd) {
        section(&mut out, "Cargo.toml", &text);
    }
    if words {
        out.push_str("\n==> user\n");
    }
    Some(out)
}

fn related(cwd: &Path) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(cwd.join(AI)) else {
        return Vec::new();
    };
    let root = canonical(cwd);
    let mut seen = vec![canonical(&cwd.join(AI))];
    let mut out = Vec::new();
    for name in declared(&text) {
        let target = canonical(&cwd.join(&name));
        if !target.starts_with(&root) || !target.is_file() || seen.contains(&target) {
            continue;
        }
        let Ok(body) = std::fs::read_to_string(&target) else {
            continue;
        };
        seen.push(target);
        out.push((name, body));
    }
    out
}

fn declared(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open: Option<(bool, usize)> = None;
    let mut block = String::new();
    for line in text.lines() {
        let head = line.trim_start();
        let ticks = head.bytes().take_while(|&b| b == b'`').count();
        match open {
            None if ticks >= 3 => {
                open = Some((head[ticks..].trim() == "prepare", ticks));
                block.clear();
            }
            Some((prepare, width)) if ticks >= width && head[ticks..].trim().is_empty() => {
                if prepare && let Ok(paths) = serde_yaml::from_str::<Vec<String>>(&block) {
                    out.extend(paths.into_iter().map(|p| p.trim().to_string()));
                }
                open = None;
            }
            Some((true, _)) => {
                block.push_str(line);
                block.push('\n');
            }
            _ => {}
        }
    }
    out.retain(|p| !p.is_empty());
    out
}

fn manifest(cwd: &Path) -> Option<String> {
    let text = std::fs::read_to_string(cwd.join("Cargo.toml")).ok()?;
    let mut out = String::new();
    let mut keep = false;
    for line in text.lines() {
        let head = line.trim();
        if head.starts_with('[') {
            keep = SECTIONS.contains(&head);
        }
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    (!out.is_empty()).then_some(out)
}

fn section(out: &mut String, header: &str, body: &str) {
    out.push_str("\n==> ");
    out.push_str(header);
    out.push('\n');
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
}

fn canonical(path: &Path) -> PathBuf {
    crate::platform::env::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
