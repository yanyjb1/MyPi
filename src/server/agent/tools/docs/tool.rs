// The `docs` tool: read a skill SKILL.md body, or a project wiki page.

use anyhow::{Result, anyhow};

use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::contract::view::CallRecord;
use crate::server::agent::tools::skill;
use crate::server::agent::tools::spec::{Args, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const TYPE: usize = 0;
const NAME: usize = 1;

const PARAMS: &[Param] = &[
    Param::new(
        "type",
        Kind::Choice(&["skill", "wiki"]),
        "`skill` reads one SKILL.md body by its scoped name; `wiki` reads a project wiki page.",
    ),
    Param::new(
        "name",
        Kind::Text,
        "A scoped skill name, `project:<name>` or `global:<name>`, for `skill`; append `:<relpath>` to read a reference document beside SKILL.md; a wiki page name for `wiki`, or `ALL` to list every page.",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "docs",
    about: "Read a skill's SKILL.md body or a project wiki page from the docs folder.",
    fields: "type is always needed; name names the skill or the wiki page.",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let kind = args.choice(TYPE)?;
    let name = args.str(NAME)?;
    let cwd = env.workspace.cwd();
    let text = match kind.as_str() {
        "skill" => skill::read(&cwd, &name).ok_or_else(|| anyhow!("no such skill: {name}"))?,
        "wiki" => wiki(&cwd, &name)?,
        _ => return Err(anyhow!("unknown type: {kind}")),
    };
    Ok(ToolOutput::text(text))
}

fn wiki(cwd: &std::path::Path, name: &str) -> Result<String> {
    let root = cwd.join("docs").join("wiki");
    let pages = wiki_pages(&root);
    if name == "ALL" {
        let mut out = String::new();
        for (page, _) in &pages {
            out.push_str(page);
            out.push('\n');
        }
        return Ok(out);
    }
    for (page, path) in &pages {
        if page == name {
            let text = std::fs::read_to_string(path)?;
            return Ok(text);
        }
    }
    Err(anyhow!("unknown wiki page: {name}"))
}

fn wiki_pages(root: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
                let rel = path.strip_prefix(root).unwrap_or(&path);
                let mut name = String::new();
                for (i, part) in rel.components().enumerate() {
                    if i > 0 {
                        name.push('-');
                    }
                    let part = part.as_os_str().to_string_lossy();
                    name.push_str(part.trim_end_matches(".md"));
                }
                out.push((name, path));
            }
        }
    }
    out.sort();
    out
}

fn summary(call: &CallRecord) -> String {
    summary::flat(&format!(
        "{} {}",
        summary::field(call, "type").unwrap_or_default(),
        summary::field(call, "name").unwrap_or_default()
    ))
}
