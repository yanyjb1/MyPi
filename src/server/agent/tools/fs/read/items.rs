// The `:!item` mode: a header the model remembers, answered by every matching `Item` whole with every line numbered.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Result, bail};
use serde_json::Value;

use super::tool::{header, sketch};
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::fs::item::{self, Item};
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::graph::{Loader, Scope, Subject};
use crate::server::agent::tools::fs::lang::{self, Table};
use crate::server::agent::tools::fs::skeleton::{self, Doc};
use crate::server::agent::tools::summary;
use crate::server::agent::tools::workspace::canonicalize_lenient;

// Every item under `path` whose header matches `wanted`, whole, every line numbered.
pub(crate) fn answer(
    env: &mut Env,
    path: &Path,
    wanted: &str,
    batch: &BTreeSet<PathBuf>,
) -> Result<(String, Vec<Value>)> {
    let cwd = canonicalize_lenient(&env.workspace.cwd());
    let drawn = render(path, &cwd, wanted, &env.run.lang, batch)?;
    for (file, body) in &drawn.seen {
        env.seen.stamp(file.clone(), body);
    }
    Ok((drawn.text, drawn.stains))
}

struct Rendered {
    text: String,
    seen: Vec<(PathBuf, Arc<String>)>,
    stains: Vec<Value>,
}

fn render(
    path: &Path,
    cwd: &Path,
    wanted: &str,
    loader: &Loader,
    batch: &BTreeSet<PathBuf>,
) -> Result<Rendered> {
    let needle = summary::flat(wanted);
    anyhow::ensure!(!needle.is_empty(), "`:!item` names no block header");

    let mut out = String::new();
    let mut seen: Vec<(PathBuf, Arc<String>)> = Vec::new();
    let mut stains: Vec<Value> = Vec::new();
    for file in scope(path, loader).iter() {
        let Some(text) = loader.read(file) else {
            continue;
        };
        let table = loader.table(file, &text);
        let hits = item::find_by_header(&table, &needle);
        if hits.is_empty() {
            continue;
        }
        let doc = Doc::new(file, &text);

        if loader.is_dir(path) {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&header(&view::rel(&lang::root(cwd, file), file)));
        }
        for hit in &hits {
            out.push_str(&block(&doc, &table, *hit));
        }
        if let Some(graph) = lang::module_graph(file)
            && graph.admits.is_some()
        {
            let names: BTreeSet<String> = table
                .pieces()
                .into_iter()
                .filter(|(at, line)| {
                    hits.iter().any(|hit| hit.contains(*at))
                        && lang::shape(&table, line) == Some("heading")
                })
                .filter_map(|(_, line)| line.exact.as_deref().map(heading_name))
                .collect();
            let subject = Subject {
                file,
                text: Arc::new(masked_text(&doc.raw, &hits)),
                scope: Scope::Parts(names),
            };
            out.push_str(&sketch(graph, loader, &subject, batch));
        }
        if let Some(entry) = doc.stains_entry(|line| {
            hits.iter()
                .any(|hit| line >= hit.first() && line <= hit.last())
        }) {
            stains.push(entry);
        }
        seen.push((file.clone(), text));
    }

    if out.is_empty() {
        bail!("{}", empty(path, &needle, cwd, loader));
    }

    Ok(Rendered {
        text: out,
        seen,
        stains,
    })
}

fn heading_name(exact: &str) -> String {
    exact.trim_start_matches('#').trim().to_string()
}

fn masked_text(raw: &[&str], hits: &[Item<'_>]) -> String {
    let mut text = String::new();
    for (index, line) in raw.iter().enumerate() {
        if hits.iter().any(|hit| hit.contains(index)) {
            text.push_str(line);
        }
        text.push('\n');
    }
    text
}

fn scope(path: &Path, loader: &Loader) -> Arc<[PathBuf]> {
    if loader.is_dir(path) {
        loader.files(path)
    } else {
        Arc::from([path.to_path_buf()])
    }
}

const HEAD_WORDS: usize = 5;

fn short_head(text: &str) -> String {
    let mut words = text.split_whitespace();
    let picked: Vec<&str> = words.by_ref().take(HEAD_WORDS).collect();
    if words.next().is_some() {
        format!("{}…", picked.join(" "))
    } else {
        picked.join(" ")
    }
}

fn block(doc: &Doc<'_>, table: &Table, hit: Item<'_>) -> String {
    let end = hit.close.min(doc.raw.len().saturating_sub(1));
    let mut out = match item::outer(table, hit.open) {
        Some(outer) => format!(
            "{} ({})  {}..{}\n",
            short_head(hit.exact_str()),
            short_head(outer.exact_str()),
            hit.first(),
            end + 1
        ),
        None => format!(
            "{}  {}..{}\n",
            short_head(hit.exact_str()),
            hit.first(),
            end + 1
        ),
    };
    for index in hit.open..=end {
        let Some(line) = doc.line(index) else {
            continue;
        };
        skeleton::push_line(&mut out, index + 1, line, true, true, doc.width);
    }
    out
}

fn empty(path: &Path, needle: &str, cwd: &Path, loader: &Loader) -> String {
    let named = view::rel(&lang::root(cwd, path), path);
    if loader.is_file(path) && lang::owner(path).is_none() {
        format!("`:!item` requires a supported structured file; `{named}` has no structural parser")
    } else {
        format!(
            "`:!item` found no block under `{named}` starting with `{needle}`; copy the header from `:!skeleton` or `grep`, or use a window read"
        )
    }
}
