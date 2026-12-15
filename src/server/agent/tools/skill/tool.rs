// The `skill` tool: read one skill's SKILL.md body or a sibling reference document.

use anyhow::{Result, anyhow};

use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::contract::view::CallRecord;
use crate::server::agent::tools::spec::{Args, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

use super::store;

const NAME: usize = 0;

const PARAMS: &[Param] = &[Param::new(
    "name",
    Kind::Text,
    "A scoped skill name, `project:<name>` or `global:<name>`; append `:<relpath>` to read a reference document beside SKILL.md.",
)];

pub(crate) const TOOL: Tool = Tool {
    name: "skill",
    about: "Read a skill's SKILL.md body or one of its sibling reference documents.",
    fields: "name is always needed.",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let name = args.str(NAME)?;
    let cwd = env.workspace.cwd();
    let text = store::read(&cwd, &name).ok_or_else(|| anyhow!("no such skill: {name}"))?;
    Ok(ToolOutput::text(text))
}

fn summary(call: &CallRecord) -> String {
    summary::flat(&summary::field(call, "name").unwrap_or_default())
}
