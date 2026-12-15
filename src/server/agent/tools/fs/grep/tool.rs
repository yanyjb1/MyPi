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
    Param::new(
        "query",
        Kind::Text,
        "Exact literal text match by default; pass `regex: true` to use regular expression syntax (`|`, `.*`, `\\s`), or use a relation query (`A::b`, `A.b`, `#id`, `.class`, `Class.method`, or symbol name).",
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
    about: "Part of the FS family (`read`, `grep`, `splice`/`edit`, `write`). Structural code/doc search and cross-file relation radar across indexed workspace trees. Unlike plain `grep`/`rg` that only prints isolated matching lines, this tool groups hits by their enclosing function/struct/section so you immediately get usable context and exact 1-based line numbers, and authorizes displayed files for editing.",
    fields: "- Why it differs from plain `grep`: Designed to give you complete, actionable context in one shot without extra file reads. Matches are automatically grouped into density tiers by item count:\n\
             - Tier 1 (few items): Expands each enclosing function/block in full with key and hit line numbers.\n\
             - Tier 2 (moderate items): Shows each matched item's structural outline plus hit lines.\n\
             - Tier 3 (many items): Lists per-file item counts with hit lines and enclosing item headers within a 500-row budget (`[+N more files]` if truncated). When the footer says `DOWNSHIFTED`, pass `lavish: true` to upgrade one tier, narrow `scope`, or call `read` with `path: \"<file>:!item\"` and `start` set to an item header.\n\
             - Cross-file relation radar: For languages with symbol indexing, `query` also resolves declarations and references (`A::b`, `A.b`, `#id`, `.class`, `Class.method`, or bare symbol names) across files.\n\
             - Indexed scope: Searches source, structured config/data, and structured docs (e.g. Markdown) inside detected project trees. Unindexed files (`.txt`, `.log`, or files outside the source tree) are skipped—use `read` for those.",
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
