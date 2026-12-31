// Find a template, read its YAML tool list, and render its `{{...}}` variables.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use serde::Deserialize;

use crate::server::agent::tools::contract::env::Env;

#[derive(Deserialize)]
struct Front {
    tools: Option<Vec<String>>,
}

pub(crate) struct Template {
    pub(crate) body: String,
    pub(crate) tools: Vec<String>,
}

// The name an answer file takes when the call gives none: the template's own file stem.
pub(crate) fn stem(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    file.strip_suffix(".md").unwrap_or(file).to_string()
}

// Sorted `.md` template entries under one agents folder: `(stem, placeholders)`.
pub(crate) fn entries(dir: &Path) -> Vec<(String, Vec<String>)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.extension().and_then(|ext| ext.to_str()) == Some("md")
            && let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
        {
            let vars = std::fs::read_to_string(&path)
                .map(|text| {
                    let body = split_front(&text).map(|(_, body)| body).unwrap_or(&text);
                    placeholders(body)
                })
                .unwrap_or_default();
            out.push((stem.to_string(), vars));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub(crate) fn format_entry(name: &str, vars: &[String]) -> String {
    if vars.is_empty() {
        format!("- {name}")
    } else {
        format!("- {name} (vars: {})", vars.join(", "))
    }
}

// Global template names and their variable slots, formatted for a new session's system prompt.
pub fn global_index(dir: &Path) -> String {
    let list = entries(dir);
    if list.is_empty() {
        return String::new();
    }
    let mut out = String::from("Available global task templates:\n");
    for (name, vars) in list {
        out.push_str(&format_entry(&name, &vars));
        out.push('\n');
    }
    out
}

fn placeholders(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            break;
        };
        let name = after[..end].trim();
        if !name.is_empty() && !out.iter().any(|existing: &String| existing == name) {
            out.push(name.to_string());
        }
        rest = &after[end + 2..];
    }
    out
}

pub(crate) fn load(
    env: &Env,
    project: &Path,
    name: &str,
    vars: &BTreeMap<String, String>,
    parent_tools: &BTreeSet<String>,
) -> Result<Template> {
    let path = find(env, project, name)?;
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read the template {}", path.display()))?;
    let (front, body) = split_front(&text)?;
    let front: Front = serde_yaml::from_str(front).context("invalid template YAML")?;
    let tools = front.tools.context("the template must declare `tools`")?;
    anyhow::ensure!(
        !tools.is_empty(),
        "the template's `tools` must not be empty"
    );
    for tool in &tools {
        if tool == "task" {
            bail!("a template cannot include `task`");
        }
        anyhow::ensure!(
            parent_tools.contains(tool),
            "template tool `{tool}` is not in the parent's roster"
        );
    }
    let body = render(body, vars)?;
    Ok(Template { body, tools })
}

fn find(env: &Env, project: &Path, name: &str) -> Result<PathBuf> {
    let file = if name.ends_with(".md") {
        name.to_string()
    } else {
        format!("{name}.md")
    };
    let local = project.join("agents").join(&file);
    if local.is_file() {
        return Ok(local);
    }
    let global = env.defaults.global_agents.join(&file);
    if global.is_file() {
        return Ok(global);
    }
    let raw = Path::new(name);
    let path = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        env.workspace.cwd().join(raw)
    };
    anyhow::ensure!(
        path.is_file(),
        "no template `{name}`; looked at {}, {}, and {}",
        local.display(),
        global.display(),
        path.display()
    );
    Ok(path)
}

fn split_front(text: &str) -> Result<(&str, &str)> {
    let rest = text
        .strip_prefix("---\r\n")
        .or_else(|| text.strip_prefix("---\n"))
        .context("the template must start with a `---` YAML block")?;
    let mut offset = 0usize;
    for chunk in rest.split_inclusive('\n') {
        let line = chunk.trim_end_matches(['\r', '\n']);
        if line == "---" {
            let front = rest[..offset].trim_end_matches(['\r', '\n']);
            let body = &rest[offset + chunk.len()..];
            return Ok((front, body));
        }
        offset += chunk.len();
    }
    bail!("the template's YAML block is not closed")
}

fn render(body: &str, vars: &BTreeMap<String, String>) -> Result<String> {
    let mut found = BTreeSet::new();
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            bail!("unclosed `{{{{` in the template");
        };
        let name = after[..end].trim();
        anyhow::ensure!(!name.is_empty(), "empty variable name in the template");
        let value = vars
            .get(name)
            .ok_or_else(|| anyhow::anyhow!("the template needs a value for `{name}`"))?;
        found.insert(name);
        out.push_str(value);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    for name in vars.keys() {
        anyhow::ensure!(
            found.contains(name.as_str()),
            "variable `{name}` is not used by the template"
        );
    }
    Ok(out)
}
