// The commit a batch carries: its files set in their own language's style, its paths compared with what the user's git already held, and the survivors handed to git by path. Runs once, after the batch's last write.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::fs::lang;
use crate::server::agent::tools::fs::lang::graph::view::plural;
use crate::server::agent::tools::fs::text::Eol;

// What one commit has to say: every line the committing answer prints, in order.
pub(crate) fn commit(env: &mut Env) -> Vec<String> {
    let Some(message) = env.run.audit.pending.take() else {
        return Vec::new();
    };
    let Some(root) = crate::git::root(&env.workspace.cwd()) else {
        env.ledger.files.clear();
        return vec!["nothing committed: this directory is not in a git repository".to_string()];
    };
    let stop = env.stop.clone();
    let mut plan = set(env, &root, &stop);
    if plan.paths.is_empty() {
        if !plan.refused {
            env.ledger.files.clear();
        }
        return plan.lines;
    }
    let fresh: Vec<String> = plan
        .paths
        .iter()
        .filter(|name| !crate::git::tracked(&root, name))
        .cloned()
        .collect();
    let result = crate::git::add(&root, &fresh)
        .and_then(|()| crate::git::record(&root, &message, &plan.paths));
    match result {
        Ok(()) => plan.lines.push(format!(
            "committed {}: {}",
            plural(plan.paths.len(), "file"),
            subject(&message)
        )),
        Err(why) => {
            plan.lines.push(format!("commit refused: {why}"));
            return plan.lines;
        }
    }
    for path in &plan.laid {
        env.seen.files.remove(path);
    }
    env.ledger.files.clear();
    plan.lines
}

struct Plan {
    paths: Vec<String>,
    laid: Vec<PathBuf>,
    lines: Vec<String>,
    refused: bool,
}

fn set(env: &mut Env, root: &Path, stop: &Arc<Stop>) -> Plan {
    let mut plan = Plan {
        paths: Vec::new(),
        laid: Vec::new(),
        lines: Vec::new(),
        refused: false,
    };
    let mut collided: Vec<String> = Vec::new();
    let mut ignored: Vec<String> = Vec::new();
    let mut candidates: Vec<(PathBuf, String)> = Vec::new();
    for file in env.ledger.files.clone() {
        let Some(name) = crate::git::relative(root, &file.path) else {
            plan.lines.push(format!(
                "written outside the repository, nothing for git to record: {}",
                file.path.display()
            ));
            continue;
        };
        if file.deleted {
            if file.tracked {
                plan.paths.push(name);
            } else {
                plan.lines.push(format!(
                    "deleted an untracked file, nothing for git to record: {name}"
                ));
            }
            continue;
        }
        if file.dirty {
            collided.push(name);
            continue;
        }
        if crate::git::ignored(root, &name) {
            ignored.push(name);
            continue;
        }
        candidates.push((file.path, name));
    }
    if !collided.is_empty() {
        plan.lines.push(format!(
            "commit refused: these files held your uncommitted changes before this session touched them: {}. Commit or stash them, then write `.commitmessage` again.",
            collided.join(", ")
        ));
        plan.paths.clear();
        plan.refused = true;
        return plan;
    }
    for (path, name) in candidates {
        if env.defaults.lang_support
            && let Some(text) = lay_out(&path, stop)
        {
            match write(&path, &text) {
                Ok(()) => {
                    env.run.lang.forget(&path);
                    plan.laid.push(path);
                }
                Err(e) => {
                    plan.lines
                        .push(format!("{name}: the layout could not be written: {e}"));
                    continue;
                }
            }
        }
        plan.paths.push(name);
    }
    if !ignored.is_empty() {
        plan.lines.push(format!(
            "not committed, a rule in .gitignore holds them: {}",
            ignored.join(", ")
        ));
    }
    if plan.paths.is_empty() {
        plan.lines
            .push("nothing to commit: no tracked file of this session changed".to_string());
    }
    plan
}

fn lay_out(path: &Path, stop: &Arc<Stop>) -> Option<String> {
    let formatter = lang::format(path)?;
    let current = std::fs::read_to_string(path).ok()?;
    let text = formatter(&current, path, stop)?;
    (text != current).then_some(text)
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, Eol::of(text).write(text))
}

fn subject(message: &str) -> String {
    let line = message.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        "no message".to_string()
    } else {
        line.chars().take(60).collect()
    }
}
