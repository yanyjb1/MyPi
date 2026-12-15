// The `grep` tool: hits inside the source tree a call stands in, each with the item around it.

use anyhow::Result;

use super::{render, scan};

use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::contract::view::CallRecord;
use crate::server::agent::tools::spec::{Args, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const QUERY: usize = 0;
const REGEX: usize = 1;
const SCOPE: usize = 2;
const LAVISH: usize = 3;

const PARAMS: &[Param] = &[
    Param::req(
        "query",
        Kind::Text,
        "Exact literal text match by default; pass `regex: true` for regex, or use a relation query (`A::b`, `A.b`, `#id`, `.class`, `Class.method`, or symbol name).",
    ),
    Param::df(
        "regex",
        Kind::Flag,
        "Set to `true` when `query` uses regular expression syntax (default: `false`, exact literal match).",
        "false",
    ),
    Param::new(
        "scope",
        Kind::TextList,
        "Optional list of paths inside the session's source tree or under a top-level temp dir: a directory, an indexed file, or a glob pattern (`*`, `?`, `[...]`, `**`). A pattern without a leading directory starts at the workspace root. Omit to search the whole workspace tree.",
    ),
    Param::df(
        "lavish",
        Kind::Flag,
        "Raise output detail by one tier (e.g. tier 2 -> full tier 1 blocks, tier 3 -> outlined tier 2) when results are downshifted.",
        "false",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "grep",
    about: "Structural code/doc search and cross-file symbol relation radar across indexed workspace trees. Groups hits by enclosing function/struct/section with 1-based line numbers and authorizes displayed files for editing.",
    fields: "Matches adapt by item count: Tier 1 expands full blocks; Tier 2 shows outlines + hit lines; Tier 3 lists per-file counts + hit lines (500-row budget). On downshift, pass `lavish: true`, narrow `scope`, or use `read` with `:!item`. Unindexed files (`.txt`, `.log`, outside source tree) are skipped—use `read`.",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let query = args.str(QUERY)?;
    anyhow::ensure!(!query.is_empty(), "`query` is empty");
    let regex = args.flag(REGEX)?;
    let lavish = args.flag(LAVISH)?;
    let mut scope = args.str_list(SCOPE)?;
    let zone = scan::zone(&env.workspace.cwd(), &scope, &env.run.lang);
    let matcher = if regex {
        scan::Matcher::pattern(&query)?
    } else {
        scan::Matcher::text(&query)
    };
    let scope = scan::roots(&zone, &mut scope, &env.run.lang);
    let files = scan::collect(&scope.picked, &matcher, &env.run.lang);
    let mode = if regex { "regex" } else { "literal" };
    let (text, shown, stains) = render::answer(
        &query,
        mode,
        &files,
        &zone,
        &env.run.lang,
        env.defaults.grep,
        lavish,
        &scope,
    );
    render::stamp(&mut env.seen, &files, &shown);
    let mut produced = ToolOutput::text(text);
    if stains.as_array().is_some_and(|rows| !rows.is_empty()) {
        produced.memo = Some(serde_json::json!({ "spans": stains }));
    }
    Ok(produced)
}

fn summary(call: &CallRecord) -> String {
    summary::flat(&summary::field(call, "query").unwrap_or_default())
}
